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
    private final Map<String,Long> fingerprints=new LinkedHashMap<>();
    Uri restoreUri;
    private BackupArchive.Prepared prepared;

    DocumentServices(Context ctx) {
        this.ctx=ctx;
        store=new ArchiveStore(ctx);
        pdfs=new SavedPdfStore(ctx);
    }
    private static long bytes(File dir,boolean clean){
        File[] entries=dir.listFiles();
        long size=0;
        if(entries!=null)for(File f:entries){
            if(f.isDirectory())size+=bytes(f,clean);
            else if(clean)f.delete();
            else size+=f.length();
        }
        return size;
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
        List<List<Number>> rectangles=call.argument("masks");
        List<PageEdit.Mask> masks=new ArrayList<>();
        if(rectangles!=null)for(List<Number> r:rectangles)masks.add(new PageEdit.Mask(
                r.get(0).doubleValue(),r.get(1).doubleValue(),r.get(2).doubleValue(),r.get(3).doubleValue()));
        return new PageEdit.Recipe(quad(call.argument("quad")),call.argument("turns"),
                ScanProcessing.ColorMode.values()[(int)call.argument("mode")],
                new Settings(s.get(0),s.get(1),s.get(2),s.get(3),s.size()>4?s.get(4):0,s.size()>5?s.get(5):0),masks);
    }
    private File source(MethodCall call) throws IOException {
        return privateFile(call.argument("source"), TransferProvider.folder(ctx,"capture"),
                new File(ctx.getFilesDir(),"documents"), new File(ctx.getNoBackupFilesDir(),"draft"));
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
        LocalVision.start(ctx);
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
                var scan=ImagePipeline.proposals(preview,card?85.6/53.98:0,guided,Boolean.TRUE.equals(call.argument("split")));
                var detect=scan.result();
                result.put("weakEdge",detect.weakEdge());
                result.put("confidence",detect.confidence());
                result.put("engine",LocalVision.stats());
                List<Object> proposals=new ArrayList<>(),cards=new ArrayList<>();
                for(Quad q:scan.proposals())proposals.add(points(q));
                for(Quad q:scan.cards())cards.add(points(q));
                result.put("proposals",proposals);
                result.put("cards",cards);
                alternate=detect.quad();
                // A close-up ID can have a stronger border around its text.
                double ratio=(double)preview.getWidth()/preview.getHeight();
                // Only reject an interior panel on close-ups. A distant ID can occupy
                // much less than 60% of a landscape camera image and still have four clean edges.
                Point[] p=alternate.points();
                double u=0,v=0;
                for(int i=0;i<4;i++){
                    Point a=p[i],b=p[(i+1)%4];
                    double length=Math.hypot((a.x()-b.x())*ratio,a.y()-b.y());
                    if((i&1)==0)u+=length;else v+=length;
                }
                double shape=Math.max(u,v)/Math.max(.0001,Math.min(u,v));
                boolean supported=detect.detected()&&detect.weakEdge()<0&&Math.abs(shape-85.6/53.98)<.22;
                boolean partial=card && !supported && Math.abs(Math.max(ratio,1/ratio)-85.6/53.98)<.13
                        && Geometry.area(p)<.6;
                if (partial || !alternate.valid())alternate=Quad.full();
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
            try {
                Bitmap crop=ImagePipeline.previewCrop(preview,bounds);
                try {
                    result.putAll(PhotoInsights.inspect(crop));
                    if(id==null && !Boolean.TRUE.equals(call.argument("split"))){
                        String same=similar(crop);
                        if(same!=null)result.put("duplicate",same);
                    }
                } finally {crop.recycle();}
            } catch(IOException | RuntimeException ignored) {}
            if(recipe!=null) {
                result.put("quad",points(recipe.crop()));
                result.put("turns",recipe.turns());
                result.put("mode",recipe.color().ordinal());
                Settings s=recipe.settings();
                result.put("strength",List.of(s.scanner(),s.shadows(),s.haze(),s.spots(),s.color(),s.clarity()));
                List<Object> masks=new ArrayList<>();
                for(var m:recipe.masks())masks.add(List.of(m.l(),m.t(),m.r(),m.b()));
                result.put("masks",masks);
            } else if(id!=null && index>=0 && call.argument("source")==null) {
                result.put("quad",points(Quad.full()));
                result.put("mode",0);
                result.put("strength",List.of(0,0,0,0));
            }
            return result;
        } finally {preview.recycle();}
    }
    private String similar(Bitmap crop) {
        long query=PhotoInsights.hash(crop);
        if(Long.bitCount(query)<5)return null;
        List<Document> docs=store.documents();
        if(fingerprints.size()>512)fingerprints.clear();
        int count=0;
        for(int i=docs.size()-1;i>=0 && count<100;i--)for(File page:docs.get(i).pages()){
            if(++count>100)return null;
            try {
                Long key=fingerprints.get(page.getPath());
                if(key==null){
                    Bitmap image=ImagePipeline.decode(page,100);
                    try{key=PhotoInsights.hash(image);}finally{image.recycle();}
                    fingerprints.put(page.getPath(),key);
                }
                if(Long.bitCount(query^key)<=6)return docs.get(i).id();
            }catch(IOException ignored){}
        }
        return null;
    }
    private List<Object> choices(MethodCall call) throws IOException{
        List<List<Number>> quads=call.argument("quads");
        Bitmap src=ImagePipeline.decode(source(call),800);
        Bitmap b=ImagePipeline.rotate(src,call.argument("turns"));
        if(src!=b)src.recycle();
        List<Object> results=new ArrayList<>();
        try{
            for(var values:quads){
                Bitmap cropped=ImagePipeline.previewCrop(b,quad(values));
                try{
                    Bitmap thumb=Bitmap.createScaledBitmap(cropped,240,Math.max(1,Math.min(360,240*cropped.getHeight()/cropped.getWidth())),true);
                    try{results.add(Map.of("image",jpeg(thumb),"suggest",PhotoInsights.inspect(cropped).get("suggest")));}
                    finally{if(thumb!=cropped)thumb.recycle();}
                }finally{cropped.recycle();}
            }
            return results;
        }finally{b.recycle();}
    }
    private String exportJpeg(MethodCall call)throws IOException{
        File file=new File(TransferProvider.folder(ctx,"exports"),UUID.randomUUID()+".jpg");
        Bitmap image=ImagePipeline.render(source(call),recipe(call));
        List<File> temps=new ArrayList<>();
        try{
            try(OutputStream out=Files.newOutputStream(file.toPath())){if(!image.compress(Bitmap.CompressFormat.JPEG,97,out))throw new IOException();}
            image.recycle();
            watermark(file,call.argument("water"),temps);
            if(!temps.isEmpty())Files.copy(temps.get(0).toPath(),file.toPath(),java.nio.file.StandardCopyOption.REPLACE_EXISTING);
            return file.getPath();
        }catch(IOException | RuntimeException failure){file.delete();throw failure;}
        finally{if(!image.isRecycled())image.recycle();for(File temp:temps)temp.delete();}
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
                try {
                    Map<String,Object> result=new HashMap<>(PhotoInsights.inspect(plain));
                    result.put("before",jpeg(plain));result.put("after",jpeg(filtered));
                    result.put("ratio",(double)plain.getWidth()/plain.getHeight());
                    if(Boolean.TRUE.equals(call.argument("samples"))){
                        List<Object> samples=new ArrayList<>();
                        List<List<Integer>> presets=call.argument("presets");
                        Bitmap thumb=Bitmap.createScaledBitmap(plain,146,Math.max(1,Math.min(188,146*plain.getHeight()/plain.getWidth())),true);
                        try{
                            for(var p:presets){
                                Bitmap sample=ImagePipeline.previewProcessing(thumb,ScanProcessing.ColorMode.values()[p.get(0)],
                                    new Settings(p.get(1),p.get(2),p.get(3),p.get(4),p.get(5),p.get(6)));
                                try{samples.add(jpeg(sample));}finally{sample.recycle();}
                            }
                        }finally{if(thumb!=plain)thumb.recycle();}
                        result.put("samples",samples);
                    }
                    return result;
                }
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
            boolean planning=call.method.equals("plan");
            Number factor=call.argument("calibration");
            double scale=factor==null?1:Math.min(1.07,Math.max(.94,factor.doubleValue()));
            var layout=PdfExport.Layout.valueOf(call.argument("layout"));
            String format=call.argument("format");
            var paper=new PdfExport.Paper("Letter".equals(format)?215.9:210,
                    "Letter".equals(format)?279.4:"A5".equals(format)?148:297,
                    ((Number)call.argument("gap")).doubleValue(),((Number)call.argument("radius")).doubleValue(),
                    call.argument("compact"),call.argument("guides"));
            List<PdfExport.DocumentImages> items=new ArrayList<>();
            for(Document d:documents) {
                List<PdfExport.Image> images=new ArrayList<>();
                for(File page:d.pages())images.add(planning?PdfExport.readImage(page):watermark(page,call.argument("water"),temps));
                CardSize dim=d.cardSize();
                if(scale!=1&&CardSize.valid(dim.width()*scale,dim.height()*scale))
                    dim=new CardSize(dim.width()*scale,dim.height()*scale);
                items.add(new PdfExport.DocumentImages(DocumentType.forLabel(d.category()),dim,images));
            }
            List<PdfExport.Sheet> sheets=new ArrayList<>();
            List<Object> plans=new ArrayList<>();
            Map<String,List<Number>> coords=call.argument("positions");
            for(var sheet:PdfExport.layoutDocuments(items,layout,paper)){
                List<PdfExport.Placement> places=new ArrayList<>();
                List<Object> boxes=new ArrayList<>();
                double free=sheet.height();
                for(var box:sheet.placements())free=Math.min(free,box.y());
                double shift=Math.max(0,Math.min(8,(free-12)/2));
                for(var box:sheet.placements()){
                    String k=sheets.size()+"."+places.size();
                    double x=box.x(),y=sheet.height()-box.y()-box.height();
                    boolean card=box.width()<=132.01 && box.height()<=180.01 && y>=11.99 &&
                        (box.cornerRadius()>0 || Math.abs(y-12)<.0001 || sheet.placements().size()>1);
                    if(card){
                        y+=shift;
                        if(coords!=null&&coords.containsKey(k)){
                            List<Number> xy=coords.get(k);
                            double left=xy.get(0).doubleValue(),top=xy.get(1).doubleValue();
                            if(left>=0 && top>=0 && left+box.width()<=sheet.width()+1e-6 && top+box.height()<=sheet.height()+1e-6){
                                x=left;y=top;
                            }
                        }
                    }
                    places.add(new PdfExport.Placement(box.image(),x,sheet.height()-y-box.height(),
                        box.width(),box.height(),box.rotated(),box.cornerRadius()));
                    if(planning)boxes.add(Map.of("path",box.image().file().getPath(),"key",k,"x",x,"y",y,"w",box.width(),"h",box.height(),
                        "turn",box.rotated(),"radius",box.cornerRadius(),"card",card));
                }
                sheets.add(new PdfExport.Sheet(sheet.width(),sheet.height(),places));
                if(planning)plans.add(Map.of("width",sheet.width(),"height",sheet.height(),"boxes",boxes));
            }
            if(planning)return Map.of("sheets",plans);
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
    private boolean archivePass(MethodCall c)throws Exception{
        var prefs=ctx.getSharedPreferences("archiveGate",Context.MODE_PRIVATE);
        String salt=prefs.getString("salt",null),expected=prefs.getString("hash",null);
        String op=c.argument("operation");
        if("enabled".equals(op))return expected!=null;
        if(expected==null && !"set".equals(op))return false;
        if(expected!=null && "set".equals(op))return false;
        byte[] bytes=new byte[16];
        if(expected==null)new java.security.SecureRandom().nextBytes(bytes);
        else bytes=Base64.getDecoder().decode(salt);
        char[] chars=password(c);if(chars==null || chars.length<6)return false;
        var spec=new javax.crypto.spec.PBEKeySpec(chars,bytes,310000,256);
        Arrays.fill(chars,'\0');
        byte[] hash;
        try{hash=javax.crypto.SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).getEncoded();}
        finally{spec.clearPassword();}
        if(expected==null)return prefs.edit().putString("salt",Base64.getEncoder().encodeToString(bytes))
                .putString("hash",Base64.getEncoder().encodeToString(hash)).commit();
        if(!java.security.MessageDigest.isEqual(hash,Base64.getDecoder().decode(expected)))return false;
        return !"remove".equals(op)||prefs.edit().clear().commit();
    }

    Object call(MethodCall c) throws Exception {
        String id=c.argument("id"), path=c.argument("path"), title=c.argument("title");
        switch(c.method) {
            case "engine": LocalVision.start(ctx);return LocalVision.stats();
            case "storage":case "clean":{
                boolean clean="clean".equals(c.method);
                return Map.of("docs",bytes(new File(ctx.getFilesDir(),"documents"),false),
                    "pdfs",bytes(new File(ctx.getFilesDir(),"saved-pdfs"),false),
                    "temp",bytes(TransferProvider.folder(ctx,"exports"),clean)+bytes(TransferProvider.folder(ctx,"capture"),clean));
            }
            case "stash":{
                File dir=new File(ctx.getNoBackupFilesDir(),"draft");
                Files.createDirectories(dir.toPath());
                File saved=new File(dir,"scan.jpg");
                Files.copy(source(c).toPath(),saved.toPath(),java.nio.file.StandardCopyOption.REPLACE_EXISTING);
                return saved.getPath();
            }
            case "clearDraft":return new File(ctx.getNoBackupFilesDir(),"draft/scan.jpg").delete();
            case "inspectDoc": {
                Document d=find(id);
                List<Object> pages=new ArrayList<>();
                for(File f:d.pages()){
                    Bitmap b=ImagePipeline.decode(f,420);
                    try{
                        double area=1;
                        var recipe=store.editablePage(d,pages.size()).recipe();
                        if(recipe!=null)area=Geometry.area(recipe.crop().points());
                        pages.add(PhotoInsights.quality(b,area));
                    }finally{b.recycle();}
                }
                return pages;
            }
            case "documents": {
                List<Object> docs=new ArrayList<>(),archive=new ArrayList<>();
                for(Document d:store.documents())docs.add(doc(d));
                for(var e:pdfs.list())archive.add(Map.of("title",e.title(),"path",e.file().getPath(),"date",e.date(),"protected",e.protectedPdf()));
                return Map.of("docs",docs,"archive",archive);
            }
            case "rename": {
                Document d=find(id); String category=c.argument("category"); store.rename(d,title,category==null?d.category():category); return true;
            }
            case "swap": store.swap(find(id));return true;
            case "choices":return choices(c);
            case "exportJpeg":return exportJpeg(c);
            case "archivePass":return archivePass(c);
            case "sample": {
                byte[] bytes=c.argument("image");File dest=capture();
                Integer variant=c.argument("variant");
                if(variant!=null&&variant>0){
                    Bitmap src=BitmapFactory.decodeByteArray(bytes,0,bytes.length);
                    if(src==null)throw new IOException();
                    Bitmap frame=Bitmap.createBitmap(1320,900,Bitmap.Config.ARGB_8888);
                    try{
                        Canvas canvas=new Canvas(frame);canvas.drawColor(0xff323943);
                        Paint paint=new Paint(Paint.FILTER_BITMAP_FLAG);
                        if(variant==3)canvas.drawBitmap(src,new Rect(90,90,1230,810),new Rect(180,110,1096,688),paint);
                        else {
                            canvas.drawBitmap(src,variant==2?-235:0,0,paint);
                            if(variant==1){
                                paint.setShader(new RadialGradient(860,386,215,new int[]{Color.WHITE,Color.WHITE,0x00ffffff},new float[]{0,.2f,1},Shader.TileMode.CLAMP));
                                canvas.drawCircle(860,386,215,paint);
                            }
                        }
                        bytes=jpeg(frame);
                    }finally{src.recycle();frame.recycle();}
                }
                Files.write(dest.toPath(),bytes);return dest.getPath();
            }
            case "resize": store.resizeCard(find(id),new CardSize(c.argument("width"),c.argument("height"))); return true;
            case "delete": store.delete(find(id)); return true;
            case "renamePdf": pdfs.rename(entry(path),title);return true;
            case "deletePdf": pdfs.delete(entry(path));return true;
            case "analyze":return analyze(c);
            case "save":return save(c);
            case "process":return process(c);
            case "calibration":{
                File f=new File(TransferProvider.folder(ctx,"exports"),UUID.randomUUID()+".pdf");
                android.graphics.pdf.PdfDocument pdf=new android.graphics.pdf.PdfDocument();
                try{
                    var page=pdf.startPage(new android.graphics.pdf.PdfDocument.PageInfo.Builder(595,842,1).create());
                    Canvas canvas=page.getCanvas();Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG);
                    float l=150,r=l+100*72/25.4f;
                    canvas.drawLine(l,210,r,210,ink);
                    for(int i=0;i<=100;i++){float x=l+i*72/25.4f;canvas.drawLine(x,210,x,i%10==0?188:204,ink);}
                    ink.setTextSize(14);canvas.drawText("100 mm    /    100%",l,170,ink);
                    pdf.finishPage(page);
                    try(var stream=Files.newOutputStream(f.toPath())){pdf.writeTo(stream);}
                }finally{pdf.close();}
                return Map.of("format","A4","landscape",false,"count",1,"title","100 mm","path",f.getPath());
            }
            case "plan":case "pdf":return pdf(c);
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
