package iq.mustamsakati.rebuild.smokecheck;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.ContentValues;
import android.content.Context;
import android.content.ContextWrapper;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.media.ExifInterface;
import android.net.Uri;
import android.os.Bundle;
import android.provider.MediaStore;
import android.system.Os;
import java.io.*;
import java.lang.reflect.*;
import java.nio.file.Files;
import java.util.*;

/** Exercise the installed release APK, including Flutter's real Java channel argument types. */
public final class ScanSmoke extends Instrumentation {
    private Object services;
    private Constructor<?> request;
    private Method invoke;

    @Override public void onCreate(Bundle args) { super.onCreate(args); start(); }

    private static Method method(Class<?> type, String name, Class<?>... types) throws Exception {
        Method m = type.getDeclaredMethod(name, types);
        m.setAccessible(true);
        return m;
    }

    private Object call(String name, Map<String, Object> args) throws Exception {
        return invoke.invoke(services, request.newInstance(name, args));
    }

    private static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }

    private static void photo(OutputStream out, Bitmap.CompressFormat format) throws Exception {
        try (out) {
            Bitmap b = Bitmap.createBitmap(1800, 1200, Bitmap.Config.ARGB_8888);
            b.eraseColor(Color.DKGRAY);
            Paint ink = new Paint();
            ink.setColor(Color.WHITE);
            new Canvas(b).drawRect(180, 140, 1620, 1050, ink);
            check(b.compress(format, 96, out), "fixture");
            b.recycle();
        }
    }

    private void scan(File source, boolean camera) throws Exception {
        Map<String, Object> args = new HashMap<>();
        args.put("camera", camera);
        args.put("card", true);
        args.put("id", null);
        args.put("index", -1);
        args.put("source", source.getPath());
        args.put("category", "البطاقة الوطنية");
        args.put("title", "Test");
        Map<?,?> preview = (Map<?,?>) call("analyze", args);
        check(((byte[]) preview.get("image")).length > 100, "no preview");
        check((int) preview.get("width") == (camera ? 960 : 1440), "orientation or scaling");
        check(((List<?>) preview.get("auto")).size() == 8, "missing corners");
        args.put("source", preview.get("source"));
        args.put("quad", preview.get("auto"));
        args.put("mode", 0);
        args.put("turns", 0);
        args.put("strength", List.of(22, 32, 14, 18));
        Map<?,?> processed = (Map<?,?>) call("process", args);
        check(((byte[])processed.get("after")).length > 100, "empty processed photo");
        args.put("strength",List.of(22,32,14,18,5,14));
        args.put("mode",2);
        args.put("masks",List.of(List.of(.35,.35,.65,.65)));
        args.put("samples",true);
        args.put("presets",List.of(List.of(2,22,32,14,18,5,14), List.of(4,48,30,0,0,0,0)));
        Map<?,?> grey=(Map<?,?>)call("process",args);
        check(((List<?>)grey.get("samples")).size()==2,"missing filter samples");
        args.put("quads",List.of(preview.get("auto")));
        check(((List<?>)call("choices",args)).size()==1,"crop choice previews");
        String output=(String)call("exportJpeg",args);
        Bitmap redacted=android.graphics.BitmapFactory.decodeFile(output);
        check(Color.red(redacted.getPixel(redacted.getWidth()/2,redacted.getHeight()/2))<8,"redaction missing from JPG");
        redacted.recycle();
        call("discard",Map.of("path",output));
        Map<?,?> doc = (Map<?,?>) call("save", args);
        call("discard", Map.of("path", source.getPath()));
        check(!source.exists(), "temporary file was not removed");
        args.put("source", null);
        args.put("index", 0);
        args.put("id", doc.get("id"));
        Map<?,?> saved = (Map<?,?>) call("analyze", args);
        check(saved.get("masks").equals(args.get("masks")),"missing saved masks");
        check(saved.get("strength").equals(args.get("strength")),"missing color and clarity");
        check(saved.get("quad").equals(args.get("quad")), "missing saved crop");
        args.put("source", saved.get("source"));
        call("save", args);
        check(((List<?>)call("inspectDoc",Map.of("id",doc.get("id")))).size()==1,"missing quality metrics");
        var options=new HashMap<String,Object>();
        options.put("ids",List.of(doc.get("id"),doc.get("id")));
        options.put("format","A4");options.put("layout","MIXED");options.put("title","Test");
        options.put("gap",6.0);options.put("radius",3.18);options.put("compact",true);options.put("guides",true);
        options.put("positions",Map.of("0.0",List.of(105.0,28.0),"0.1",List.of(12.0,28.0)));
        Map<?,?> plan=(Map<?,?>)call("plan",options);
        var sheet=(Map<?,?>)((List<?>)plan.get("sheets")).get(0);
        var boxes=(List<?>)sheet.get("boxes");
        var first=(Map<?,?>)boxes.get(0);var second=(Map<?,?>)boxes.get(1);
        check(boxes.size()==2&&first.get("y").equals(second.get("y"))&&first.get("y").equals(28.0)
           &&first.get("w").equals(85.6)&&first.get("h").equals(53.98),"actual-size layout");
        Map<?,?> pdf=(Map<?,?>)call("pdf",options);
        check(pdf.get("count").equals(1),"unexpected PDF pages");
        call("discard",Map.of("path",pdf.get("path")));
        var strip=(Map<?,?>)call("calibration",Map.of());
        check(new File((String)strip.get("path")).length()>100,"missing calibration strip");
        call("discard",Map.of("path",strip.get("path")));
        call("delete", Map.of("id", doc.get("id")));
    }

    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            Context target = getTargetContext();
            ClassLoader loader = target.getClassLoader();
            Class<?> service = loader.loadClass("iq.mustamsakati.rebuild.DocumentServices");
            Class<?> channel = loader.loadClass("io.flutter.plugin.common.MethodCall");
            request = channel.getConstructor(String.class, Object.class);
            invoke = method(service, "call", channel);
            var constructor = service.getDeclaredConstructor(Context.class);
            constructor.setAccessible(true);
            // Reproduce the two spellings of a private Android directory, even on a device
            // where the default directories do not contain an alias.
            File real = Files.createTempDirectory(target.getCacheDir().toPath(), "scan-test").toFile();
            File alias = new File(real.getParent(), real.getName() + "-alias");
            Os.symlink(real.getPath(), alias.getPath());
            Context sandbox = new ContextWrapper(target) {
                @Override public File getCacheDir() { return alias; }
                @Override public File getFilesDir() { return alias; }
            };
            services = constructor.newInstance(sandbox);
            File jpeg = (File) method(service, "capture").invoke(services);
            photo(new FileOutputStream(jpeg), Bitmap.CompressFormat.JPEG);
            ExifInterface meta = new ExifInterface(jpeg.getPath());
            meta.setAttribute(ExifInterface.TAG_ORIENTATION, "6");
            meta.saveAttributes();
            check(!jpeg.getCanonicalFile().toPath().startsWith(jpeg.getParentFile().toPath()),
                    "old path test should reject this valid camera file");
            var pipeline = loader.loadClass("iq.mustamsakati.rebuild.ImagePipeline");
            Bitmap fallback = (Bitmap) method(pipeline, "decodeSampled", File.class, int.class, long.class)
                    .invoke(null, jpeg, 1440, Long.MAX_VALUE);
            check(fallback.getHeight() == 900 && fallback.getWidth() == 600, "fallback EXIF");
            fallback.recycle();
            scan(jpeg, true);

            var resolver = target.getContentResolver();
            ContentValues values = new ContentValues();
            values.put(MediaStore.Images.Media.DISPLAY_NAME, "scan-smoke-" + UUID.randomUUID() + ".png");
            values.put(MediaStore.Images.Media.MIME_TYPE, "image/png");
            Uri uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values);
            try {
                photo(resolver.openOutputStream(uri), Bitmap.CompressFormat.PNG);
                File imported = (File) method(service, "importPhoto", Uri.class).invoke(services, uri);
                scan(imported, false);
            } finally { resolver.delete(uri, null, null); }

            // Regression: do not replace the correctly detected smaller card with the entire frame.
            try(InputStream sample=target.getAssets().open("flutter_assets/assets/samples/00.jpg")){
                String distant=(String)call("sample",Map.of("image",sample.readAllBytes(),"variant",3));
                try{
                    var photo=(Map<?,?>)call("analyze",Map.of("source",distant,"card",true,"index",-1));
                    var points=(List<?>)photo.get("auto");
                    double[] x={180,1096,1096,180},y={110,110,688,688};
                    double worst=0;
                    for(int j=0;j<4;j++){
                        double dx=((Number)points.get(2*j)).doubleValue()*1320-x[j];
                        double dy=((Number)points.get(2*j+1)).doubleValue()*900-y[j];
                        worst=Math.max(worst,Math.hypot(dx,dy)/916);
                    }
                    result.putString("far",String.valueOf(worst));
                    check(worst<.03,"Distant sample corner error "+worst);
                }finally{call("discard",Map.of("path",distant));}
            }
            Map<?,?> stats=(Map<?,?>)call("engine",Map.of());
            check(Boolean.TRUE.equals(stats.get("lite")) && Boolean.TRUE.equals(stats.get("cv"))
                && ((Number)stats.get("runs")).longValue()>0 && ((Number)stats.get("passes")).longValue()>0,"Vision engine failed "+stats);
            result.putString("vision",stats.toString());
            File outside = new File(real, "outside.jpg");
            photo(new FileOutputStream(outside), Bitmap.CompressFormat.JPEG);
            File escaped = new File(alias, "capture/link.jpg");
            Os.symlink(outside.getPath(), escaped.getPath());
            try {
                call("analyze", Map.of("source", escaped.getPath(), "index", -1, "card", true));
                throw new AssertionError("accepted out-of-bounds file");
            } catch (InvocationTargetException expected) {
                if (!(expected.getCause() instanceof FileNotFoundException)) throw expected;
            }
            call("discard", Map.of("path", escaped.getPath()));
            check(outside.isFile(), "deleted outside temporary area");
            result.putString("result","Camera JPEG and gallery PNG passed preview, crop, save and reopen. Verified path isolation and fallback EXIF.");
            finish(Activity.RESULT_OK, result);
        } catch (Throwable e) {
            result.putString("error", android.util.Log.getStackTraceString(e));
            finish(Activity.RESULT_CANCELED, result);
        }
    }
}
