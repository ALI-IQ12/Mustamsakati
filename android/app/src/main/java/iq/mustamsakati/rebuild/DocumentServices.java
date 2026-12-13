package iq.mustamsakati.rebuild;

import android.content.Context;
import android.graphics.*;
import android.graphics.pdf.PdfRenderer;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import io.flutter.plugin.common.MethodCall;
import java.io.*;
import java.nio.file.Files;
import java.util.*;
import iq.mustamsakati.rebuild.Geometry.Point;
import iq.mustamsakati.rebuild.Geometry.Quad;
import iq.mustamsakati.rebuild.ArchiveStore.Document;
import iq.mustamsakati.rebuild.ScanProcessing.Settings;

/** Serial background worker. Only small previews and paths cross the platform channel. */
final class DocumentServices {
    private final Context ctx;
    private final ArchiveStore store;
    private final SavedPdfStore pdfs;
    Uri restoreUri;
    private BackupArchive.Prepared prepared;

    DocumentServices(Context ctx) {
        this.ctx=ctx;
        store=new ArchiveStore(ctx);
        pdfs=new SavedPdfStore(ctx);
    }
    File capture() { return new File(TransferProvider.folder(ctx,"capture"),UUID.randomUUID()+".jpg"); }
    // A device can expose the same private directory as /data/user/0/... and /data/data/...
    // Resolve both sides before checking containment. Keep the app's spelling for archive lookups.
    private static File privateFile(String path, File... roots) throws IOException {
        if (path == null) throw new FileNotFoundException();
        var target = new File(path).getCanonicalFile().toPath();
        for (File root : roots) {
            var base = root.getCanonicalFile().toPath();
            if (target.startsWith(base) && !target.equals(base) && Files.isRegularFile(target)) {
                return root.toPath().resolve(base.relativize(target)).toFile();
            }
        }
        throw new FileNotFoundException();
    }
    File exportable(String path) throws IOException {
        return privateFile(path, TransferProvider.folder(ctx,"exports"), new File(ctx.getFilesDir(),"saved-pdfs"));
    }
    File importPhoto(Uri uri) throws IOException {
        if (uri == null || !"content".equals(uri.getScheme())) throw new IOException();
        File dest = capture();
        try (InputStream in = ctx.getContentResolver().openInputStream(uri);
             OutputStream out = new FileOutputStream(dest)) {
            if (in == null) throw new FileNotFoundException();
            byte[] buffer = new byte[65536];
            long bytes = 0;
            for (int n; (n = in.read(buffer)) != -1;) {
                if ((bytes += n) > 80L * 1024 * 1024) throw new IOException();
                out.write(buffer, 0, n);
            }
            if (bytes == 0) throw new IOException();
        } catch (IOException | RuntimeException failure) {
            dest.delete();
            throw failure;
        }
        return dest;
    }
    void prune() {
        long cutoff=System.currentTimeMillis()-86_400_000L;
        BackupArchive.prune(ctx.getFilesDir(),cutoff);
        for(String kind:List.of("capture","exports")) {
            File[] files=TransferProvider.folder(ctx,kind).listFiles();
            if(files!=null) for(File file:files) if(file.lastModified()<cutoff) file.delete();
        }
    }
    void close() { if(prepared!=null)prepared.close(); prepared=null; }
    private Document find(String id) throws IOException {
        for(Document d:store.documents()) if(d.id().equals(id))return d;
        throw new IOException("Document unavailable");
    }
    private SavedPdfStore.Entry entry(String path) throws IOException {
        for(var e:pdfs.list())if(e.file().getPath().equals(path))return e;
        throw new IOException("PDF unavailable");
    }
    private static Map<String,Object> doc(Document d) {
        List<String> paths=new ArrayList<>();
        for(File file:d.pages())paths.add(file.getPath());
        return Map.of("id",d.id(),"title",d.title(),"category",d.category(),"date",d.date(),
                "pages",paths,"width",d.cardSize().width(),"height",d.cardSize().height());
    }
    private static List<Double> points(Quad quad) {
        List<Double> values=new ArrayList<>();
        for(Point p:quad.points()){values.add(p.x());values.add(p.y());}
        return values;
    }
    private static Quad quad(List<Number> values) {
        Point[] p=new Point[4];
        for(int i=0;i<4;i++)p[i]=new Point(values.get(2*i).doubleValue(),values.get(2*i+1).doubleValue());
        return new Quad(p[0],p[1],p[2],p[3]);
    }
    private static PageEdit.Recipe recipe(MethodCall call) {
        List<Integer> s=call.argument("strength");
        return new PageEdit.Recipe(quad(call.argument("quad")),call.argument("turns"),
                ScanProcessing.ColorMode.values()[(int)call.argument("mode")],
                new Settings(s.get(0),s.get(1),s.get(2),s.get(3)));
    }
    private File source(MethodCall call) throws IOException {
        return privateFile(call.argument("source"), TransferProvider.folder(ctx,"capture"),
                new File(ctx.getFilesDir(),"documents"));
    }
    private static byte[] jpeg(Bitmap image) throws IOException {
        ByteArrayOutputStream buf=new ByteArrayOutputStream();
        if(!image.compress(Bitmap.CompressFormat.JPEG,94,buf))throw new IOException();
        return buf.toByteArray();
    }
    private Map<String,Object> analyze(MethodCall call) throws IOException {
        String id=call.argument("id");
        int index=call.argument("index");
        PageEdit.Recipe recipe=null;
        File file;
        if(call.argument("source")==null) {
            var editable=store.editablePage(find(id),index);
            file=editable.source();
            recipe=editable.recipe();
        } else file=source(call);
        boolean card=call.argument("card");
        Bitmap preview=ImagePipeline.decode(file,ImagePipeline.PREVIEW_EDGE);
        try {
            Map<String,Object> result=new HashMap<>();
            result.put("source",file.getPath());
            result.put("image",jpeg(preview));
            result.put("width",preview.getWidth());
            result.put("height",preview.getHeight());
            boolean guided=Boolean.TRUE.equals(call.argument("camera"));
            Quad bounds=Quad.full(), alternate=bounds;
            boolean uncertain=true;
            try {
                var detect=ImagePipeline.detect(preview,card?85.6/53.98:0,guided);
                alternate=detect.quad();
                // A close-up ID can have a stronger border around its text.
                double ratio=(double)preview.getWidth()/preview.getHeight();
                boolean partial=card && Math.abs(Math.max(ratio,1/ratio)-85.6/53.98)<.13
                        && Geometry.area(alternate.points())<.6;
                if (detect.detected() && !partial && alternate.valid()) {
                    bounds=alternate;
                    uncertain=detect.weakEdge()!=-1;
                }
            } catch (RuntimeException unavailable) {
                // Manual cropping still works when no automatic proposal can be computed.
                android.util.Log.w("Scan", "Edge detection unavailable");
            }
            result.put("auto",points(bounds));
            result.put("alternate",points(alternate));
            result.put("uncertain",uncertain);
            try {
                var review=ImagePipeline.reviewCapture(preview,bounds);
                result.put("soft",review.softDetails());
                result.put("blue",review.blueCast());
            } catch (IOException | RuntimeException unavailable) {
                // Quality hints are optional. Never discard a decoded photo for a missing hint.
                result.put("soft",false);
                result.put("blue",false);
            }
            if(recipe!=null) {
                result.put("quad",points(recipe.crop()));
                result.put("turns",recipe.turns());
                result.put("mode",recipe.color().ordinal());
                Settings s=recipe.settings();
                result.put("strength",List.of(s.scanner(),s.shadows(),s.haze(),s.spots()));
            } else if(id!=null && index>=0 && call.argument("source")==null) {
                result.put("quad",points(Quad.full()));
                result.put("mode",0);
                result.put("strength",List.of(0,0,0,0));
            }
            return result;
        } finally {preview.recycle();}
    }
    private Map<String,Object> process(MethodCall call) throws IOException {
        var edits=recipe(call);
        Bitmap unrotated=ImagePipeline.decode(source(call),ImagePipeline.PREVIEW_EDGE);
        Bitmap rotated=ImagePipeline.rotate(unrotated,edits.turns());
        if(rotated!=unrotated)unrotated.recycle();
        try {
            Bitmap plain=ImagePipeline.previewCrop(rotated,edits.crop());
            try {
                Bitmap filtered=ImagePipeline.previewProcessing(plain,edits.color(),edits.settings());
                try { return Map.of("before",jpeg(plain),"after",jpeg(filtered)); }
                finally { filtered.recycle(); }
            } finally {plain.recycle();}
        } finally {rotated.recycle();}
    }
    private Map<String,Object> save(MethodCall call) throws IOException {
        var edits=recipe(call);
        File file=source(call);
        Bitmap rendered=ImagePipeline.render(file,edits);
        try {
            return doc(store.savePage(call.argument("id"),call.argument("title"),call.argument("category"),"",
                    call.argument("index"),rendered,file,edits));
        } finally {rendered.recycle();}
    }
    private static char[] password(MethodCall c) {
        String s=c.argument("password");
        return s==null || s.isEmpty()?null:s.toCharArray();
    }
    private PdfExport.Image watermark(File input,String text,List<File> temps) throws IOException {
        if(text==null||text.isBlank()) return PdfExport.readImage(input);
        Bitmap original=ImagePipeline.decode(input,3200);
        Bitmap bitmap=original.copy(Bitmap.Config.ARGB_8888,true);
        original.recycle();
        try {
            Canvas canvas=new Canvas(bitmap);
            int w=bitmap.getWidth(),h=bitmap.getHeight();
            Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG);
            ink.setTypeface(Typeface.DEFAULT_BOLD);
            ink.setTextSize(Math.min(w,h)*.095f);
            ink.setTextScaleX(Math.min(1f,w*.80f/Math.max(1,ink.measureText(text))));
            ink.setTextAlign(Paint.Align.CENTER);
            canvas.rotate(-24,w/2f,h/2f);
            ink.setColor(0x85ffffff);ink.setStyle(Paint.Style.STROKE);ink.setStrokeWidth(Math.max(1,w*.001f));
            canvas.drawText(text,w/2f,h/2f,ink);
            ink.setColor(0x82691d2f);ink.setStyle(Paint.Style.FILL);
            canvas.drawText(text,w/2f,h/2f,ink);
            File temp=capture();temps.add(temp);
            try(OutputStream out=Files.newOutputStream(temp.toPath())) {
                if(!bitmap.compress(Bitmap.CompressFormat.JPEG,96,out))throw new IOException();
            }
            return new PdfExport.Image(temp,w,h);
        }finally{bitmap.recycle();}
    }
    private Map<String,Object> pdf(MethodCall call) throws IOException {
        List<Document> documents=new ArrayList<>();
        List<String> ids=call.argument("ids");
        Map<String,Document> byId=new HashMap<>();
        for(Document d:store.documents())byId.put(d.id(),d);
        for(String id:ids)documents.add(Objects.requireNonNull(byId.get(id)));
        File out=new File(TransferProvider.folder(ctx,"exports"),UUID.randomUUID()+".pdf");
        char[] key=password(call);
        List<File> temps=new ArrayList<>();
        try {
            var layout=PdfExport.Layout.valueOf(call.argument("layout"));
            String format=call.argument("format");
            var paper=new PdfExport.Paper("Letter".equals(format)?215.9:210,
                    "Letter".equals(format)?279.4:"A5".equals(format)?148:297,
                    ((Number)call.argument("gap")).doubleValue(),((Number)call.argument("radius")).doubleValue(),
                    call.argument("compact"),call.argument("guides"));
            List<PdfExport.DocumentImages> items=new ArrayList<>();
            for(Document d:documents) {
                List<PdfExport.Image> images=new ArrayList<>();
                for(File page:d.pages())images.add(watermark(page,call.argument("water"),temps));
                items.add(new PdfExport.DocumentImages(DocumentType.forLabel(d.category()),d.cardSize(),images));
            }
            var sheets=PdfExport.layoutDocuments(items,layout,paper);
            var first=sheets.get(0);
            var info=new PdfExport.PageInfo(sheets.size(),first.width()>first.height());
            try(OutputStream output=new BufferedOutputStream(Files.newOutputStream(out.toPath()))){
                PdfExport.writeSheets(sheets,List.of(),output,key,paper);
            }
            String title=call.argument("title");
            if(Boolean.TRUE.equals(call.argument("archive"))) {
                var saved=pdfs.save(out,documents,title,key!=null);
                out.delete();
                out=saved.file();
            }
            return Map.of("path",out.getPath(),"count",info.count(),"landscape",info.landscape(),"title",title,"format",format);
        } finally {for(File f:temps)f.delete();if(key!=null)Arrays.fill(key,'\0');}
    }
    private Map<String,Object> renderPdf(MethodCall call) throws IOException {
        File pdf=exportable(call.argument("path"));
        try(ParcelFileDescriptor fd=ParcelFileDescriptor.open(pdf,ParcelFileDescriptor.MODE_READ_ONLY);
            PdfRenderer renderer=new PdfRenderer(fd);
            PdfRenderer.Page page=renderer.openPage(call.argument("index"))) {
            double scale=1920.0/Math.max(page.getWidth(),page.getHeight());
            Bitmap image=Bitmap.createBitmap((int)(page.getWidth()*scale),(int)(page.getHeight()*scale),Bitmap.Config.ARGB_8888);
            try {
                image.eraseColor(Color.WHITE);
                page.render(image,null,null,PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
                int longer=Math.max(page.getWidth(),page.getHeight());
                return Map.of("count",renderer.getPageCount(),"image",jpeg(image),"landscape",image.getWidth()>image.getHeight(),
                        "format",longer<630?"A5":longer<820?"Letter":"A4");
            } finally {image.recycle();}
        }
    }
    Object call(MethodCall c) throws Exception {
        String id=c.argument("id"), path=c.argument("path"), title=c.argument("title");
        switch(c.method) {
            case "documents": {
                List<Object> docs=new ArrayList<>(),archive=new ArrayList<>();
                for(Document d:store.documents())docs.add(doc(d));
                for(var e:pdfs.list())archive.add(Map.of("title",e.title(),"path",e.file().getPath(),"date",e.date(),"protected",e.protectedPdf()));
                return Map.of("docs",docs,"archive",archive);
            }
            case "rename": {
                Document d=find(id); store.rename(d,title,d.category()); return true;
            }
            case "resize": store.resizeCard(find(id),new CardSize(c.argument("width"),c.argument("height"))); return true;
            case "delete": store.delete(find(id)); return true;
            case "renamePdf": pdfs.rename(entry(path),title);return true;
            case "deletePdf": pdfs.delete(entry(path));return true;
            case "analyze":return analyze(c);
            case "save":return save(c);
            case "process":return process(c);
            case "pdf":return pdf(c);
            case "renderPdf":return renderPdf(c);
            case "discard": {
                try {
                    privateFile(path, TransferProvider.folder(ctx,"capture"),
                            TransferProvider.folder(ctx,"exports")).delete();
                } catch (FileNotFoundException ignored) {
                    // Already removed or outside the temporary directories.
                }
                return true;
            }
            case "backup": {
                File file=new File(TransferProvider.folder(ctx,"exports"),UUID.randomUUID()+".msk");
                char[] pw=password(c);
                try(OutputStream out=Files.newOutputStream(file.toPath())) {
                    BackupArchive.create(ctx.getFilesDir(),out,pw,"[]".getBytes(java.nio.charset.StandardCharsets.UTF_8));
                    return file.getPath();
                }catch(Exception e){file.delete();throw e;}
                finally {if(pw!=null)Arrays.fill(pw,'\0');}
            }
            case "prepare": {
                close();
                char[] pw=password(c);
                try(InputStream input=ctx.getContentResolver().openInputStream(restoreUri)) {
                    prepared=BackupArchive.prepare(ctx.getFilesDir(),input,pw);
                    return List.of(prepared.preview().working(),prepared.preview().saved());
                }finally{if(pw!=null)Arrays.fill(pw,'\0');}
            }
            case "apply": {
                try {if(Boolean.TRUE.equals(c.argument("accept")))prepared.apply();}
                finally {close();restoreUri=null;}
                return true;
            }
            default:throw new IllegalArgumentException("Unknown action");
        }
    }
}
