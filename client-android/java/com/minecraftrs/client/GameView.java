package com.minecraftrs.client;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.os.SystemClock;
import android.view.MotionEvent;
import android.view.SurfaceHolder;
import android.view.SurfaceView;

/**
 * Minimal first-person client for the minecraft-rs simulation.
 *
 * Renderer: wall-column raycasting (one ray per screen column, DDA on the
 * Rust side via simRaycastStrip). Pitch shifts the horizon line.
 * Controls: left thumb = joystick (walk/sprint), drag elsewhere = look,
 * on-screen buttons = jump / break / place.
 */
public class GameView extends SurfaceView implements SurfaceHolder.Callback, Runnable {
    // --- simulation -------------------------------------------------------
    private long sim;
    private static final float EYE_HEIGHT = 1.62f;

    // --- render config ----------------------------------------------------
    private static final int COLS = 160;          // rays per frame
    private static final float FOV_DEG = 70f;     // must match the Rust side
    private static final int SKY = 0xFF8CB8F0;
    private static final int FLOOR = 0xFF2E2A24;

    private final int[] ray = new int[COLS];
    private final float[] pos = new float[3];

    // --- input state ------------------------------------------------------
    private float yaw, pitch;
    private float joyX, joyY;                     // joystick knob offset (px)
    private float lastLookX, lastLookY;
    private int joyPointer = -1, lookPointer = -1, jumpPointer = -1;
    private boolean jumpHeld;

    // --- loop -------------------------------------------------------------
    private Thread loop;
    private volatile boolean running;

    // --- drawing ----------------------------------------------------------
    private final Paint paint = new Paint();
    private final Paint textPaint = new Paint(Paint.ANTI_ALIAS_FLAG);

    public GameView(Context context) {
        super(context);
        getHolder().addCallback(this);
        setFocusable(true);
        paint.setStyle(Paint.Style.FILL);
        textPaint.setColor(Color.WHITE);
        textPaint.setTextAlign(Paint.Align.CENTER);
    }

    /** Stops the loop and frees the native simulation. */
    public void release() {
        stopLoop();
        if (sim != 0) {
            SimLib.simFree(sim);
            sim = 0;
        }
    }

    // --- lifecycle --------------------------------------------------------

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        if (sim == 0) {
            sim = SimLib.simNew(System.nanoTime());
        }
        startLoop();
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        stopLoop();
    }

    private void startLoop() {
        running = true;
        loop = new Thread(this, "game-loop");
        loop.start();
    }

    private void stopLoop() {
        running = false;
        if (loop != null) {
            try {
                loop.join();
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
            loop = null;
        }
    }

    // --- game loop --------------------------------------------------------

    @Override
    public void run() {
        long prev = SystemClock.uptimeMillis();
        long acc = 0;
        while (running) {
            long now = SystemClock.uptimeMillis();
            acc += now - prev;
            prev = now;

            // Fixed 20 TPS simulation with catch-up, like vanilla.
            int ticks = 0;
            while (acc >= 50 && ticks < 5) {
                tickSim();
                acc -= 50;
                ticks++;
            }
            if (acc > 250) {
                acc = 0;
            }

            render();
            long spent = SystemClock.uptimeMillis() - now;
            if (spent < 15) {
                SystemClock.sleep(15 - spent);
            }
        }
    }

    private void tickSim() {
        float mag = (float) Math.hypot(joyX, joyY);
        float norm = Math.max(mag, 1f);
        float strafe = clamp(joyX / norm);
        float forward = clamp(-joyY / norm);
        SimLib.simTick(sim, forward, strafe, jumpHeld, false, yaw, pitch);
    }

    private static float clamp(float v) {
        return Math.max(-1f, Math.min(1f, v));
    }

    // --- rendering --------------------------------------------------------

    private void render() {
        SurfaceHolder holder = getHolder();
        Canvas c = null;
        try {
            c = holder.lockCanvas();
            if (c == null) {
                return;
            }
            synchronized (holder) {
                drawFrame(c);
            }
        } finally {
            if (c != null) {
                try {
                    holder.unlockCanvasAndPost(c);
                } catch (IllegalStateException ignored) {
                }
            }
        }
    }

    private void drawFrame(Canvas c) {
        int w = c.getWidth();
        int h = c.getHeight();

        SimLib.simPlayerPos(sim, pos);
        float eyeX = pos[0];
        float eyeY = pos[1] + EYE_HEIGHT;
        float eyeZ = pos[2];

        // Horizon shifts with pitch (clamped so walls stay on screen).
        float horizon = h / 2f + clamp(pitch / 89f) * h * 0.45f;

        c.drawColor(SKY);
        paint.setColor(FLOOR);
        c.drawRect(0, horizon, w, h, paint);

        float focal = (w / 2f) / (float) Math.tan(Math.toRadians(FOV_DEG) / 2);
        float tanHalf = (float) Math.tan(Math.toRadians(FOV_DEG) / 2);

        SimLib.simRaycastStrip(sim, eyeX, eyeY, eyeZ, yaw, COLS, ray);
        for (int i = 0; i < COLS; i++) {
            int v = ray[i];
            int id = v & 0xFFF;
            if (id == 0) {
                continue;
            }
            float dist = ((v >>> 12) & 0xFFFF) / 1000f;
            boolean vertical = (v >>> 28) != 0;

            // Angle-space rays -> tan-projected screen x.
            float t = i / (float) (COLS - 1) - 0.5f;
            float sx = w / 2f + (w / 2f) * (float) (Math.tan(t * Math.toRadians(FOV_DEG)) / tanHalf);

            // Wall spans one block at the player's feet level: top edge is
            // (1 - EYE) above the eye, bottom edge EYE below it.
            float top = horizon + focal * (EYE_HEIGHT - 1f) / dist;
            float bottom = horizon + focal * EYE_HEIGHT / dist;

            float bright = 1f - Math.min(dist / 24f, 0.82f);
            if (!vertical) {
                bright *= 0.78f; // north/south faces read darker
            }
            paint.setColor(shade(colorFor(id), bright));
            c.drawRect(sx, top, sx + w / COLS + 1f, bottom, paint);
        }

        drawHud(c, w, h);
    }

    private static int shade(int color, float f) {
        int r = (int) (((color >> 16) & 0xFF) * f);
        int g = (int) (((color >> 8) & 0xFF) * f);
        int b = (int) ((color & 0xFF) * f);
        return 0xFF000000 | (r << 16) | (g << 8) | b;
    }

    private static int colorFor(int id) {
        switch (id) {
            case 1: return 0xFF8F8F8F;  // stone
            case 2: return 0xFF5D923B;  // grass
            case 3: return 0xFF8A5A32;  // dirt
            case 4: return 0xFF7A7A7A;  // cobblestone
            case 5: return 0xFF9C7F4E;  // planks
            case 7: return 0xFF3A3A3A;  // bedrock
            case 12: return 0xFFD9CF9A; // sand
            case 13: return 0xFF9B9484; // gravel
            case 14: return 0xFFC8B440; // gold ore
            case 15: return 0xFFB09080; // iron ore
            case 16: return 0xFF565656; // coal ore
            case 17: return 0xFF6B512F; // log
            case 18: return 0xFF3E6B27; // leaves
            case 20: return 0xFFC8E8F0; // glass
            case 35: return 0xFFE8E8E8; // wool
            case 50: return 0xFFFFD75E; // torch
            default: return 0xFFFF00FF; // unknown
        }
    }

    private void drawHud(Canvas c, int w, int h) {
        // Crosshair.
        paint.setColor(0xFFFFFFFF);
        c.drawRect(w / 2f - 10, h / 2f - 1, w / 2f + 10, h / 2f + 1, paint);
        c.drawRect(w / 2f - 1, h / 2f - 10, w / 2f + 1, h / 2f + 10, paint);

        // Joystick.
        float jr = joyRadius(h);
        float jx = joyCenterX(w);
        float jy = joyCenterY(h);
        paint.setColor(0x66000000);
        c.drawCircle(jx, jy, jr, paint);
        paint.setColor(0xAAFFFFFF);
        c.drawCircle(jx + joyX, jy + joyY, jr / 3f, paint);

        // Buttons.
        float br = btnRadius(h);
        textPaint.setTextSize(br * 0.32f);
        button(c, w - br * 1.6f, h - br * 1.6f, br, jumpHeld ? 0xCC66BB66 : 0x66000000, "JUMP");
        button(c, w - br * 4.4f, h - br * 1.6f, br, 0x66000000, "BREAK");
        button(c, w - br * 4.4f, h - br * 4.6f, br, 0x66000000, "PLACE");
    }

    private void button(Canvas c, float cx, float cy, float r, int color, String label) {
        paint.setColor(color);
        c.drawCircle(cx, cy, r, paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(3);
        paint.setColor(0xFFFFFFFF);
        c.drawCircle(cx, cy, r, paint);
        paint.setStyle(Paint.Style.FILL);
        c.drawText(label, cx, cy + textPaint.getTextSize() / 3f, textPaint);
    }

    // --- input ------------------------------------------------------------

    private static float joyRadius(int h) {
        return Math.max(60f, h / 4.5f);
    }

    private static float joyCenterX(int w) {
        return w * 0.18f;
    }

    private static float joyCenterY(int h) {
        return h - Math.max(60f, h / 4.5f) - 24f;
    }

    private static float btnRadius(int h) {
        return Math.max(34f, h / 8f);
    }

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        int w = getWidth();
        int h = getHeight();
        float jr = joyRadius(h);
        float jcx = joyCenterX(w);
        float jcy = joyCenterY(h);
        float br = btnRadius(h);
        float jumpX = w - br * 1.6f;
        float jumpY = h - br * 1.6f;
        float breakX = w - br * 4.4f;
        float breakY = h - br * 1.6f;
        float placeX = w - br * 4.4f;
        float placeY = h - br * 4.6f;

        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
            case MotionEvent.ACTION_POINTER_DOWN: {
                int idx = e.getActionIndex();
                int pid = e.getPointerId(idx);
                float x = e.getX(idx);
                float y = e.getY(idx);
                if (hit(x, y, jumpX, jumpY, br)) {
                    jumpPointer = pid;
                    jumpHeld = true;
                } else if (hit(x, y, breakX, breakY, br)) {
                    SimLib.simBreakAt(sim, yaw, pitch);
                } else if (hit(x, y, placeX, placeY, br)) {
                    SimLib.simPlaceAt(sim, yaw, pitch);
                } else if (hit(x, y, jcx, jcy, jr * 1.6f) && joyPointer == -1) {
                    joyPointer = pid;
                    updateJoy(x, y, jcx, jcy, jr);
                } else if (lookPointer == -1) {
                    lookPointer = pid;
                    lastLookX = x;
                    lastLookY = y;
                }
                return true;
            }
            case MotionEvent.ACTION_MOVE: {
                for (int i = 0; i < e.getPointerCount(); i++) {
                    int pid = e.getPointerId(i);
                    float x = e.getX(i);
                    float y = e.getY(i);
                    if (pid == joyPointer) {
                        updateJoy(x, y, jcx, jcy, jr);
                    } else if (pid == lookPointer) {
                        look(x - lastLookX, y - lastLookY);
                        lastLookX = x;
                        lastLookY = y;
                    }
                }
                return true;
            }
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_POINTER_UP:
            case MotionEvent.ACTION_CANCEL: {
                int idx = e.getActionIndex();
                int pid = e.getActionMasked() == MotionEvent.ACTION_CANCEL
                        ? -2 : e.getPointerId(idx);
                if (pid == joyPointer || pid == -2) {
                    joyPointer = -1;
                    joyX = 0;
                    joyY = 0;
                }
                if (pid == lookPointer || pid == -2) {
                    lookPointer = -1;
                }
                if (pid == jumpPointer || pid == -2) {
                    jumpPointer = -1;
                    jumpHeld = false;
                }
                return true;
            }
            default:
                return super.onTouchEvent(e);
        }
    }

    private void look(float dx, float dy) {
        yaw = (yaw + dx * 0.25f) % 360f;
        pitch = Math.max(-89f, Math.min(89f, pitch - dy * 0.25f));
    }

    private void updateJoy(float x, float y, float cx, float cy, float r) {
        float dx = x - cx;
        float dy = y - cy;
        float mag = (float) Math.hypot(dx, dy);
        if (mag > r) {
            dx = dx / mag * r;
            dy = dy / mag * r;
        }
        joyX = dx;
        joyY = dy;
    }

    private static boolean hit(float x, float y, float cx, float cy, float r) {
        float dx = x - cx;
        float dy = y - cy;
        return dx * dx + dy * dy <= r * r;
    }
}
