import java.io.PrintWriter;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Collection;
import java.util.Map;
import java.util.TreeMap;

/**
 * Extracts the authoritative 1.12.2 item registry, furnace smelting map and
 * crafting recipes by running the real Bootstrap.register() and reflecting
 * the registries (obf names resolved from mcp-1.12.2-srg joined.srg).
 *
 *   CL ain  = net.minecraft.item.Item   (REGISTRY = "g", maxStackSize = "k")
 *   CL aip  = net.minecraft.item.ItemStack (item = "e", stackSize = "c",
 *                                            itemDamage = "h")
 *   CL aku  = CraftingManager (REGISTRY = "a": RegistryNamespaced of IRecipe)
 *   CL akw  = ShapedRecipes    (width "b", height "c", items "d", output "e")
 *   CL akx  = ShapelessRecipes (output "a", items "b")
 *   CL akp  = FurnaceRecipes   (instance = static "a()", smeltingList = "b",
 *                               experienceList = "c")
 *   RegistryNamespaced: id = "a(Object)I", name = "b(Object)"
 *
 * Usage: java -cp game:libs/*:. DumpItems <items.csv> <smelting.csv> <recipes.csv>
 */
public class DumpItems {
    static Field f(Class<?> c, String name) throws Exception {
        Field fd = c.getDeclaredField(name);
        fd.setAccessible(true);
        return fd;
    }

    public static void main(String[] args) throws Exception {
        String itemsCsv = args.length > 0 ? args[0] : "items_1.12.2.csv";
        String smeltCsv = args.length > 1 ? args[1] : "smelting_1.12.2.csv";
        String recipesCsv = args.length > 2 ? args[2] : "recipes_1.12.2.csv";

        Class.forName("ni").getMethod("c").invoke(null); // Bootstrap.register()

        Class<?> item = Class.forName("ain");
        Object itemReg = item.getField("g").get(null);
        Method getId = itemReg.getClass().getMethod("a", Object.class);
        Method getName = itemReg.getClass().getMethod("b", Object.class);

        // ------------------------------------------------------------------
        // Item registry
        // ------------------------------------------------------------------
        Field maxStack = f(item, "k");
        @SuppressWarnings("unchecked")
        Iterable<Object> values = (Iterable<Object>) itemReg;

        PrintWriter out = new PrintWriter(itemsCsv);
        out.println("id,name,max_stack");
        TreeMap<Integer, String> rows = new TreeMap<>();
        int items = 0;
        for (Object it : values) {
            if (!item.isInstance(it)) {
                continue;
            }
            int id = (Integer) getId.invoke(itemReg, it);
            String rl = String.valueOf(getName.invoke(itemReg, it));
            String name = rl.startsWith("minecraft:") ? rl.substring(10) : rl;
            rows.put(id, name + "," + maxStack.getInt(it));
            items++;
        }
        for (Map.Entry<Integer, String> e : rows.entrySet()) {
            out.println(e.getKey() + "," + e.getValue());
        }
        out.close();
        System.err.println("items: " + items);

        // ------------------------------------------------------------------
        // Furnace smelting
        // ------------------------------------------------------------------
        Class<?> stack = Class.forName("aip");
        Field sItem = f(stack, "e");
        Field sSize = f(stack, "c");
        Field sDamage = f(stack, "h");

        Class<?> furnace = Class.forName("akp");
        Object fInstance = furnace.getMethod("a").invoke(null);
        Map<?, ?> smelting = (Map<?, ?>) f(fInstance.getClass(), "b").get(fInstance);
        Map<?, ?> experience = (Map<?, ?>) f(fInstance.getClass(), "c").get(fInstance);

        PrintWriter sm = new PrintWriter(smeltCsv);
        sm.println("in_id,in_meta,out_id,out_meta,out_count,experience");
        int smelts = 0;
        for (Map.Entry<?, ?> e : smelting.entrySet()) {
            Object in = e.getKey();
            Object result = e.getValue();
            if (in == null || result == null) {
                continue;
            }
            Object inItem = sItem.get(in);
            if (inItem == null) {
                continue; // EMPTY key
            }
            int inId = (Integer) getId.invoke(itemReg, inItem);
            int inMeta = sDamage.getInt(in);
            Object outItem = sItem.get(result);
            int outId = (Integer) getId.invoke(itemReg, outItem);
            int outMeta = sDamage.getInt(result);
            int outCount = sSize.getInt(result);
            Float xp = (Float) experience.get(result); // keyed by output stack
            sm.println(inId + "," + inMeta + "," + outId + "," + outMeta + "," + outCount + ","
                    + (xp == null ? "0" : xp));
            smelts++;
        }
        sm.close();
        System.err.println("smelting: " + smelts);

        // ------------------------------------------------------------------
        // Crafting: CraftingManager.REGISTRY (RegistryNamespaced of IRecipe)
        // ------------------------------------------------------------------
        Class<?> cm = Class.forName("aku");
        Object creg = f(cm, "a").get(null);
        Method recName = creg.getClass().getMethod("b", Object.class);
        @SuppressWarnings("unchecked")
        Iterable<Object> recipeValues = (Iterable<Object>) creg;
        Class<?> shaped = Class.forName("akw");
        Class<?> shapeless = Class.forName("akx");

        PrintWriter rc = new PrintWriter(recipesCsv);
        rc.println("name,type,width,height,out_id,out_meta,out_count,ingredients");
        int crafted = 0, skipped = 0;
        for (Object recipe : recipeValues) {
            String name = String.valueOf(recName.invoke(creg, recipe));
            if (name.startsWith("minecraft:")) {
                name = name.substring(10);
            }
            Class<?> rc2 = recipe.getClass();
            if (rc2 == shaped) {
                int w = f(shaped, "a").getInt(recipe);
                int h = f(shaped, "b").getInt(recipe);
                Object output = f(shaped, "d").get(recipe);
                Collection<?> ingr = (Collection<?>) f(shaped, "c").get(recipe); // NonNullList
                rc.println(name + ",shaped," + w + "," + h + "," + stackJson(output, getId, itemReg)
                        + "," + stackListJson(ingr.toArray(), getId, itemReg));
                crafted++;
            } else if (rc2 == shapeless) {
                Object output = f(shapeless, "a").get(recipe);
                Collection<?> ingr = (Collection<?>) f(shapeless, "b").get(recipe);
                rc.println(name + ",shapeless,0,0," + stackJson(output, getId, itemReg)
                        + "," + stackListJson(ingr.toArray(), getId, itemReg));
                crafted++;
            } else {
                skipped++;
            }
        }
        rc.close();
        System.err.println("crafting: " + crafted + " dumped, " + skipped
                + " special recipes skipped");
    }

    /** "id/meta/count" for a stack or ingredient, "" for empty. */
    static String stackJson(Object s, Method getId, Object itemIdMap) throws Exception {
        if (s == null) {
            return "";
        }
        // 1.12.2 wraps ingredients in Ingredient (akq): emit ALL accepted
        // stacks, joined by '|' (cells are ';'-separated).
        Class<?> ingredient = Class.forName("akq");
        if (ingredient.isInstance(s)) {
            Object[] accepted = (Object[]) f(ingredient, "b").get(s);
            if (accepted == null || accepted.length == 0) {
                return "";
            }
            StringBuilder sb = new StringBuilder();
            for (Object a : accepted) {
                String one = rawStackJson(a, getId, itemIdMap);
                if (one.isEmpty()) {
                    continue;
                }
                if (sb.length() > 0) {
                    sb.append('|');
                }
                sb.append(one);
            }
            return (sb.length() > 1 ? "w:" : "") + sb;
        }
        return rawStackJson(s, getId, itemIdMap);
    }

    /** "id/meta/count" for a plain ItemStack, or "" for empty. */
    static String rawStackJson(Object s, Method getId, Object itemIdMap) throws Exception {
        if (s == null) {
            return "";
        }
        Class<?> stack = s.getClass();
        Object it;
        try {
            it = f(stack, "e").get(s);
        } catch (NoSuchFieldException ex) {
            return "";
        }
        if (it == null) {
            return "";
        }
        int id = (Integer) getId.invoke(itemIdMap, it);
        int meta = f(stack, "h").getInt(s);
        int count = f(stack, "c").getInt(s);
        return id + "/" + meta + "/" + count;
    }

    static String stackListJson(Object[] stacks, Method getId, Object itemIdMap) throws Exception {
        // Separator before every entry except the first — otherwise leading
        // or consecutive EMPTY cells collapse and shift the recipe shape.
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < stacks.length; i++) {
            if (i > 0) {
                sb.append(';');
            }
            sb.append(stackJson(stacks[i], getId, itemIdMap));
        }
        return sb.toString();
    }
}
