package iq.mustamsakati.rebuild;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import org.opencv.core.Core;

// Host-only regression check. Require identical candidate order as well as coordinates.
public final class CompareOutlines {
    public static void main(String[] args) throws Exception {
        System.loadLibrary(Core.NATIVE_LIBRARY_NAME);
        Path root = Path.of(args[0]);
        int frames = 0, found = 0, count = 0;
        for (String file : new String[]{"cases.txt", "field.txt"}) {
            boolean field = file.equals("field.txt");
            int w = field ? 700 : 440, h = field ? 560 : 330;
            for (String line : Files.readAllLines(root.resolve(file))) {
                String key = line.split(" ")[0];
                byte[] rgb = Files.readAllBytes(root.resolve(key + ".rgb"));
                if (rgb.length != w*h*3) throw new AssertionError(key);
                var old = LegacyOutlines.outlines(rgb, w, h);
                var next = NativeEdges.outlines(rgb, w, h);
                if (!Arrays.deepEquals(old.toArray(), next.toArray()))
                    throw new AssertionError(key + " candidates old=" + old.size() + " new=" + next.size());
                frames++;
                if (!next.isEmpty()) found++;
                count += next.size();
            }
        }
        if (found == 0 || frames != 83) throw new AssertionError("Missing test frames");
        if (NativeEdges.coordinates(new byte[2], 440, 330) != null)
            throw new AssertionError("Invalid frame accepted");
        System.out.printf("IDENTICAL OpenCV %s contours for %d inputs, %d with candidates, %d ordered quads%n",
                          Core.VERSION, frames, found, count);
    }
}
