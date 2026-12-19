package com.minecraftrs.client;

/**
 * JNI declarations for the Rust simulation (libminecraft_jni.so).
 *
 * All handles are opaque pointers managed Rust-side; calls must come from a
 * single thread (the game loop).
 */
public final class SimLib {
    static {
        System.loadLibrary("minecraft_jni");
    }

    /** Creates a world + player; returns an opaque handle (0 = failure). */
    public static native long simNew(long seed);

    /** Frees the simulation. The handle is invalid afterwards. */
    public static native void simFree(long handle);

    /** Advances the simulation by one 50 ms tick. */
    public static native void simTick(
            long handle, float forward, float strafe,
            boolean jump, boolean sneak, float yaw, float pitch);

    /** Writes the player's feet position as [x, y, z] into out. */
    public static native void simPlayerPos(long handle, float[] out);

    /**
     * Casts one ray per screen column across a 70° horizontal FOV at eye
     * height. Writes per column into out:
     * bits 0..11 = block id (0 = sky), bits 12..27 = distance in millimeters,
     * bit 28 = vertical face hit.
     */
    public static native void simRaycastStrip(
            long handle, double eyeX, double eyeY, double eyeZ,
            float yaw, int cols, int[] out);

    /** Block id at (x, y, z), or -1 when out of bounds/unloaded. */
    public static native int simGetBlock(long handle, int x, int y, int z);

    /** Sets a block by id (client is creative-style; stone is placed). */
    public static native boolean simSetBlock(long handle, int x, int y, int z, int id);

    /** Breaks the block under the crosshair (bedrock is unbreakable). */
    public static native boolean simBreakAt(long handle, float yaw, float pitch);

    /** Places a stone block against the face under the crosshair. */
    public static native boolean simPlaceAt(long handle, float yaw, float pitch);

    private SimLib() {
    }
}
