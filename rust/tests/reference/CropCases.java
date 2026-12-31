// Synthetic cases adapted from Mustamsakati v4.0.0 tests/ScannerChecks.java, only on the CI host.
package iq.mustamsakati.rebuild;

import java.io.FileOutputStream;
import java.util.Random;

import iq.mustamsakati.rebuild.Geometry.Point;
import iq.mustamsakati.rebuild.Geometry.Quad;

public final class CropCases {
    private static final int WIDTH = 440;
    private static final int HEIGHT = 330;

    public static void main(String[] arguments) throws Exception {
        Quad slanted = new Quad(new Point(.18, .19), new Point(.87, .27),
                new Point(.74, .84), new Point(.11, .68));
        Quad left = new Quad(new Point(.035, .19), new Point(.68, .14),
                new Point(.72, .86), new Point(.06, .88));
        int[][] cases = {
            scene(slanted, 223, 58, 5, true),
            scene(slanted, 63, 216, 5, true),
            scene(slanted, 143, 114, 3, true),
            scene(left, 216, 82, 9, true),
            scene(slanted, 225, 63, 12, true),
            scene(slanted, 144, 124, 3, true),
            colorScene(left, 0x917659, 0x5280AA, 4, true),
        };
        String[] names = {"skewed light", "skewed dark", "lower contrast", "left edge", "shadows and noise",
                "very low contrast", "equal-luminance colored card"};
        for (int i = 0; i < cases.length; i++) save(names[i], cases[i], i == 3 || i == 6 ? left : slanted, false);
        difficultBorders();
    }

    // Same RGB bytes for the v4 detector and both Rust implementations.
    private static void save(String name, int[] pixels, Quad expected, boolean guided) throws Exception {
        String key = name.replace(' ', '-');
        DocumentDetector.Result result = DocumentDetector.detect(pixels, WIDTH, HEIGHT,
                guided ? 85.6 / 53.98 : 0, guided);
        StringBuilder row = new StringBuilder(key + " " + guided);
        try (var out = new java.io.BufferedOutputStream(new FileOutputStream(key + ".rgb"))) {
            for (int rgb: pixels) {out.write(rgb >> 16); out.write(rgb >> 8); out.write(rgb);}
        }
        for (Quad q: new Quad[]{expected, result.detected() ? result.quad() : Quad.full()})
            for (Point pt: q.points()) row.append(" ").append(pt.x()).append(" ").append(pt.y());
        System.out.println(row);
    }

    private static int[] scene(Quad card, int paper, int desk, int noise, boolean text) {
        return colorScene(card, paper * 0x010101, desk * 0x010101, noise, text);
    }

    private static int[] colorScene(Quad card, int paper, int desk, int noise, boolean text) {
        int[] pixels = new int[WIDTH * HEIGHT];
        Random random = new Random(24);
        for (int y = 0; y < HEIGHT; y++) for (int x = 0; x < WIDTH; x++) {
            Point p = new Point((double) x / (WIDTH - 1), (double) y / (HEIGHT - 1));
            boolean inside = true;
            for (int edge = 0; edge < 4; edge++) {
                if (Geometry.cross(card.point(edge), card.point((edge + 1) % 4), p) < 0) inside = false;
            }
            int fill = inside ? paper : desk;
            int shade = -y / 35 - Math.max(0, 18 - Math.abs(x - 240) / 8);
            if (text && inside && x > 90 && x < 260 && y > 120 && y < 210 && y % 15 < 3) {
                shade += (paper > desk ? -1 : 1) * 60;
            }
            shade += random.nextInt(2 * noise + 1) - noise;
            pixels[y * WIDTH + x] = 0xff000000 | (channel(fill >>> 16, shade) << 16)
                    | (channel(fill >>> 8, shade) << 8) | channel(fill, shade);
        }
        return pixels;
    }

    private static int channel(int color, int shade) {
        return (int) Geometry.clamp((color & 255) + shade, 0, 255);
    }

    private static int grey(int luma) {
        int v = (int) Geometry.clamp(luma, 0, 255);
        return 0xff000000 | (v * 0x010101);
    }

    private static void difficultBorders() throws Exception {
        Quad joined = new Quad(new Point(.16,.23), new Point(.83,.26), new Point(.81,.81), new Point(.14,.78));
        Quad board = new Quad(new Point(.25,.31), new Point(.75,.31), new Point(.75,.73), new Point(.25,.73));
        Quad tilted = new Quad(new Point(.21,.19), new Point(.85,.27), new Point(.77,.83), new Point(.13,.74));
        Quad[] expected = {joined, board, tilted, tilted};
        String[] names = {"adjoining bright object", "card on clipboard", "uneven light", "occluded corner"};
        for (int caseIndex = 0; caseIndex < expected.length; caseIndex++) {
            Random random = new Random(33);
            int[] pixels = new int[WIDTH * HEIGHT];
            Quad outline = expected[caseIndex];
            for (int y = 0; y < HEIGHT; y++) for (int x = 0; x < WIDTH; x++) {
                double u = x / (double) (WIDTH - 1), v = y / (double) (HEIGHT - 1);
                boolean inside = true;
                Point point = new Point(u, v);
                for (int edge = 0; edge < 4; edge++) {
                    if (Geometry.cross(outline.point(edge), outline.point((edge + 1) % 4), point) < 0) inside = false;
                }
                int value = inside ? 205 : 73;
                if (caseIndex == 0 && !inside && (u > .79 && u < .96 && v > .42 && v < .66
                        || u > .32 && u < .56 && v > .11 && v < .24 || u > .04 && u < .17 && v > .54 && v < .66)) value = 205;
                if (caseIndex == 1) value = inside ? 205 : u > .20 && u < .82 && v > .055 && v < .90 ? 144 : 32;
                if (caseIndex == 2) value = (inside ? 196 : 105) + (u > .48 ? 42 : -35) - (int) (38 * v);
                if (caseIndex == 3 && Math.hypot((u - .813) * 1.45, v - .25) < .116) value = 73;
                if (inside && x > 149 && x < 275 && y > 145 && y < 194 && y % 9 < 2) value -= 55;
                pixels[y * WIDTH + x] = grey(value + random.nextInt(7) - 3);
            }
            save(names[caseIndex], pixels, outline, caseIndex == 1);
        }
    }
}
