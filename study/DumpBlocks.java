import java.io.PrintWriter;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.TreeMap;

/**
 * Extracts the authoritative 1.12.2 block registry by running the real
 * Bootstrap.register() inside the vanilla jar and reflecting the registry.
 *
 * Mappings (from mcp-1.12.2-srg joined.srg, obfuscated -> SRG):
 *   CL ni   = net.minecraft.init.Bootstrap   (register = method "c")
 *   CL aow  = net.minecraft.block.Block
 *   Block.REGISTRY        = static field "h"  (field_149771_c)
 *   Block.blockHardness   = field "q"         (field_149782_v)
 *   Block.blockResistance = field "r"         (field_149781_w, stored *3)
 *   Block.lightOpacity    = field "m"         (field_149786_r)
 *   Block.lightValue      = field "o"         (field_149784_t)
 *   RegistryNamespaced.getIDForObject     = method "a(Object)I" (func_148757_b)
 *   RegistryNamespaced.getNameForObject   = method "b(Object)"  (func_177774_c)
 *
 * Usage: java -cp game:libs/*:. DumpBlocks <out.csv>
 */
public class DumpBlocks {
    public static void main(String[] args) throws Exception {
        // 1. Run the real registration path.
        Class.forName("ni").getMethod("c").invoke(null); // Bootstrap.register()

        // 2. Reach Block.REGISTRY.
        Class<?> block = Class.forName("aow");
        Object registry = block.getField("h").get(null);
        Method getId = registry.getClass().getMethod("a", Object.class);   // -> int
        Method getName = registry.getClass().getMethod("b", Object.class); // -> ResourceLocation

        Field hardness = block.getDeclaredField("q");
        Field resistance = block.getDeclaredField("r");
        Field lightOpacity = block.getDeclaredField("m");
        Field lightValue = block.getDeclaredField("o");
        Field material = block.getDeclaredField("x"); // field_149764_J
        for (Field f : new Field[]{hardness, resistance, lightOpacity, lightValue, material}) {
            f.setAccessible(true);
        }

        // 3. Iterate registry values (RegistrySimple is Iterable<V> of blocks).
        @SuppressWarnings("unchecked")
        Iterable<Object> values = (Iterable<Object>) registry;

        PrintWriter out = new PrintWriter(args.length > 0 ? args[0] : "blocks_1.12.2.csv");
        out.println("id,name,hardness,resistance,light_opacity,light_value,is_solid");
        TreeMap<Integer, String> rows = new TreeMap<>();
        for (Object b : values) {
            if (!block.isInstance(b)) {
                continue;
            }
            int id = (Integer) getId.invoke(registry, b);
            String rl = String.valueOf(getName.invoke(registry, b)); // "minecraft:stone"
            String name = rl.startsWith("minecraft:") ? rl.substring(10) : rl;
            float h = hardness.getFloat(b);
            float r = resistance.getFloat(b) / 3.0f; // vanilla stores resistance * 3
            int lo = lightOpacity.getInt(b);
            int lv = lightValue.getInt(b);
            Object mat = material.get(b);
            boolean solid = mat != null && (Boolean) mat.getClass().getMethod("c").invoke(mat); // blocksMovement
            rows.put(id, name + "," + fmt(h) + "," + fmt(r) + "," + lo + "," + lv + "," + solid);
        }
        for (java.util.Map.Entry<Integer, String> e : rows.entrySet()) {
            out.println(e.getKey() + "," + e.getValue());
        }
        out.close();
        System.err.println("dumped " + rows.size() + " blocks");
    }

    static String fmt(float f) {
        if (f == Math.rint(f) && Math.abs(f) < 1e6f) {
            return String.valueOf((long) f);
        }
        return String.valueOf(f);
    }
}
