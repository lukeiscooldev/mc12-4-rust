import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.HashMap;
import java.util.Map;

/**
 * Differential probe: feeds crafting grids to the REAL 1.12.2
 * CraftingManager.findMatchingRecipe and prints vanilla's result.
 *
 * stdin, one grid per line:  w|h|cell|cell|...   (w,h = 2 or 3; cell =
 * "id/meta/count" or empty). Output line per grid: "id/meta/count" or "none".
 *
 * Obf names (mcp-1.12.2-srg): Bootstrap=ni/c, Item=ain (REGISTRY=g),
 * ItemStack=aip (item=e, size=c, damage=h), InventoryCrafting=afy
 * (set slot = a(I,aip)), Container=afr, CraftingManager=aku
 * (find = a(afy,amu)aip).
 */
public class DifferentialCrafting {
    public static void main(String[] args) throws Exception {
        Class.forName("ni").getMethod("c").invoke(null); // Bootstrap.register()

        Class<?> item = Class.forName("ain");
        Object itemReg = item.getField("g").get(null);
        Method getId = itemReg.getClass().getMethod("a", Object.class);

        @SuppressWarnings("unchecked")
        Iterable<Object> values = (Iterable<Object>) itemReg;
        Map<Integer, Object> byId = new HashMap<>();
        for (Object it : values) {
            if (!item.isInstance(it)) {
                continue;
            }
            byId.put((Integer) getId.invoke(itemReg, it), it);
        }

        Class<?> stack = Class.forName("aip");
        Class<?> invCrafting = Class.forName("afy");
        Class<?> cm = Class.forName("aku");
        Method find = null;
        for (Method m : cm.getMethods()) {
            Class<?>[] p = m.getParameterTypes();
            if (p.length == 2 && p[0] == invCrafting && p[1].getSimpleName().equals("amu")
                    && m.getReturnType() == stack) {
                find = m;
            }
        }
        if (find == null) {
            throw new IllegalStateException("findMatchingRecipe not found");
        }

        Constructor<?> invCtor = null;
        for (Constructor<?> c : invCrafting.getConstructors()) {
            Class<?>[] p = c.getParameterTypes();
            if (p.length == 3 && p[0] == Class.forName("afr") && p[1] == int.class
                    && p[2] == int.class) {
                invCtor = c;
            }
        }
        Constructor<?> stackCtor = null;
        for (Constructor<?> c : stack.getConstructors()) {
            Class<?>[] p = c.getParameterTypes();
            if (p.length == 3 && p[0] == item && p[1] == int.class && p[2] == int.class) {
                stackCtor = c;
            }
        }

        Object dummyContainer = new DiffContainer();

        Field sItem = F(stack, "e");
        Field sSize = F(stack, "c");
        Field sDamage = F(stack, "h");
        Method setSlot = null;
        for (Method m : invCrafting.getMethods()) {
            Class<?>[] p = m.getParameterTypes();
            if (p.length == 2 && p[0] == int.class && p[1] == stack) {
                setSlot = m;
            }
        }

        BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
        String line;
        while ((line = in.readLine()) != null) {
            line = line.trim();
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            String[] parts = line.split("\\|", -1);
            int w = Integer.parseInt(parts[0]);
            int h = Integer.parseInt(parts[1]);
            int cells = w * h;
            if (parts.length < 2 + cells) {
                System.out.println("bad-line");
                continue;
            }
            Object inv = invCtor.newInstance(dummyContainer, w, h);
            for (int i = 0; i < cells; i++) {
                String cell = parts[2 + i].trim();
                if (cell.isEmpty()) {
                    continue;
                }
                String[] d = cell.split("/");
                int id = Integer.parseInt(d[0]);
                int meta = Integer.parseInt(d[1]);
                int count = Integer.parseInt(d[2]);
                Object itemObj = byId.get(id);
                if (itemObj == null) {
                    continue;
                }
                Object is = stackCtor.newInstance(itemObj, count, meta);
                setSlot.invoke(inv, i, is);
            }
            Object result = find.invoke(null, inv, null);
            if (result == null) {
                System.out.println("none");
            } else {
                Object rItem = sItem.get(result);
                if (rItem == null) { System.out.println("none"); continue; }
                int rid = (Integer) getId.invoke(itemReg, rItem);
                System.out.println(rid + "/" + sDamage.getInt(result) + "/" + sSize.getInt(result));
            }
        }
    }

    static Field F(Class<?> c, String name) throws Exception {
        Field fd = c.getDeclaredField(name);
        fd.setAccessible(true);
        return fd;
    }
}
