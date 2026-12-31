package iq.mustamsakati.paperstable;

import android.app.*;
import android.content.*;
import android.net.Uri;
import android.graphics.Bitmap;
import android.graphics.drawable.GradientDrawable;
import android.os.*;
import android.view.*;
import android.widget.*;
import android.provider.MediaStore;
import java.util.concurrent.*;
import java.io.*;

// Android lifecycle, View callbacks and system contracts. No document logic or image processing.
public final class Host extends Activity implements CanvasEvents, StudioSheet.Events, View.OnClickListener, View.OnTouchListener, SeekBar.OnSeekBarChangeListener {
    final StudioSheet.Owner panels=new StudioSheet.Owner(this);
    void panelStyle(int[] colors,int font){panels.set(colors,font);}
    static { System.loadLibrary("mustamsakati"); }
    private static final ExecutorService worker=Executors.newSingleThreadExecutor();
    native String dispatch(String root,String event,String value);
    private native void render(float density);
    private boolean busy;
    private float x0,y0;
    private android.graphics.drawable.GradientDrawable box;
    private int ax,ay;
    private int scroll;
    private String target="";
    private ProgressBar spinner;
    private final Handler ui=new Handler(Looper.getMainLooper());
    private int lastBars=-1;
    private Runnable deferredResult;
    private Runnable afterAuth;
    private ScrollView scrollView;
    private EditText field;
    public void onCreate(Bundle b){
        super.onCreate(b);Storage.insets(this);
        Storage.language(this);Words.load(this);
        iq.mustamsakati.rebuild.VisionBridge.init(this);
        if(b!=null)target=b.getString("target","");
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        busy=true;
        if(!Storage.root(this).exists()){
            LinearLayout wait=new LinearLayout(this);wait.setOrientation(LinearLayout.VERTICAL);
            wait.setGravity(Gravity.CENTER);wait.addView(new ProgressBar(this));
            TextView caption=new TextView(this);caption.setPadding(24,28,24,0);
            caption.setText(Words.en?"Preparing your library…":"جارٍ تجهيز مكتبتك…");
            wait.addView(caption);setContentView(wait);
        }
        worker.execute(()->{
            try{
                if(!Storage.root(this).exists()){
                    String data=iq.mustamsakati.rebuild.Legacy.installed(this);
                    String result=dispatch(getFilesDir().getAbsolutePath(),"upgrade_v4",data);
                    if(!"".equals(result))throw new IOException();
                }
            }catch(Exception failed){
                ui.post(()->{if(!isDestroyed()&&!isFinishing())Storage.failed(this);});
                return;
            }
            String command=dispatch(Storage.root(this).getAbsolutePath(),"start","");
            ui.post(()->{
                if(isDestroyed()||isFinishing())return;
                busy=false;
                render(getResources().getDisplayMetrics().density);
                if(command!=null&&!command.isEmpty())execute(command);
                if(deferredResult!=null){Runnable result=deferredResult;deferredResult=null;result.run();}
            });
        });
        getWindow().getDecorView();
    }
    protected void onSaveInstanceState(Bundle b){super.onSaveInstanceState(b);b.putString("target",target);}
    public void onBackPressed(){
        if(busy&&findViewById(7600)==null&&!Storage.root(this).exists()){finish();return;}
        View photo=findViewById(7600);
        if(photo instanceof CropImage && ((CropImage)photo).dismissTool())return;
        send("back","");
    }
    public void onClick(View v){
        String action=(String)v.getTag();
        if("paper_zoom".equals(action)){
            PaperView page=findViewById(7800);
            if(page!=null && ready())page.toggleZoom();
            return;
        }
        if(action.startsWith("rename_pdf:")){
            if(ready())new Controls(panels,this).rename(action.substring(11));
            return;
        }
        if("language".equals(action)){Words.toggle(this);render(getResources().getDisplayMetrics().density);return;}
        if("ruler".equals(action)){if(ready())new Controls(panels,this).ruler();return;}
        if(action.startsWith("swap_photo:")){if(ready())new Controls(panels,this).replace(action.substring(11));return;}
        if(action.startsWith("drag:"))return;
        if(action.equals("view")||action.equals("overview")){checked(action);return;}
        if(action.matches("print|share|save|directsave|directprint|private_pdf")){
            send("precheck:"+action,"");return;
        }
        View photo=findViewById(7600);
        if(photo instanceof CropImage){
            CropImage canvas=(CropImage)photo;
            if(!ready()){if(editing && (EditQueue.local(action)||action.equals("acceptcrop")||action.equals("back")))edits.offer(action,"");return;}
            if("regionmode".equals(action)){canvas.regionMode();return;}
            if(canvas.dismissTool() && ("proof".equals(action)||"back".equals(action)))return;
            if("cropzoom".equals(action)){canvas.toggleZoom();return;}
        }
        send(action,field==null?"":field.getText().toString());
    }
    private String stamp="";
    public void checked(String action){
        if(action.equals("private_pdf")){privateExport();return;}
        if(stamp.isEmpty()||action.startsWith("direct")){send(action,"");return;}
        if(!ready())return;
        final String mark=stamp;
        busy=true;
        worker.execute(()->{
            String file=null;
            try{file=privateCopy(new iq.mustamsakati.rebuild.PdfOptions(new char[0],mark));}
            catch(Exception ignored){}
            String result=file;
            ui.post(()->{
                busy=false;
                if(isDestroyed()||isFinishing()){if(result!=null)new File(Storage.root(this),result).delete();return;}
                if(result==null)error(Words.tr("تعذّر إنشاء العلامة المائية"));
                else if(action.equals("overview"))execute("overview:"+result);
                else send("keep_pdf:"+action,result);
            });
        });
    }
    private void stampPreview(){
        PaperView paper=findViewById(7800);
        if(paper!=null){paper.watermark(stamp);return;}
        ImageView photo=findViewById(7803);
        if(photo==null)return;
        Bitmap src=image("paper.jpg");
        if(src==null)return;
        if(stamp.isEmpty()){photo.setImageBitmap(src);return;}
        Bitmap copy=src.copy(Bitmap.Config.ARGB_8888,true);
        iq.mustamsakati.rebuild.PdfOptions.draw(new android.graphics.Canvas(copy),copy.getWidth(),copy.getHeight(),stamp,0x40000000);
        photo.setImageBitmap(copy);
    }
    private void reorder(View grip,int index){
        grip.setOnTouchListener(new View.OnTouchListener(){
            View row;float y;int scrollStart,drop;
            public boolean onTouch(View v,MotionEvent e){
                if(e.getActionMasked()==MotionEvent.ACTION_DOWN){
                    row=findViewById(90000+index);
                    if(row==null||busy)return false;
                    drop=index;y=e.getRawY();scrollStart=scrollView==null?0:scrollView.getScrollY();
                    v.getParent().requestDisallowInterceptTouchEvent(true);
                    row.setTranslationZ(16);row.setAlpha(.9f);return true;
                }
                if(row==null)return false;
                if(e.getActionMasked()==MotionEvent.ACTION_MOVE){
                    int offset=0;
                    if(scrollView!=null){
                        int[] location=new int[2];scrollView.getLocationOnScreen(location);
                        float local=e.getRawY()-location[1],edge=scrollView.getHeight()*.10f;
                        if(local<edge)scrollView.scrollBy(0,-20);
                        if(local>scrollView.getHeight()-edge)scrollView.scrollBy(0,20);
                        offset=scrollView.getScrollY()-scrollStart;
                    }
                    float dy=e.getRawY()-y+offset;row.setTranslationY(dy);
                    ViewGroup group=(ViewGroup)row.getParent();
                    int pos=group.indexOfChild(row);
                    int step=Math.max(1,row.getHeight());
                    if(pos+1<group.getChildCount())step=Math.max(step,group.getChildAt(pos+1).getTop()-row.getTop());
                    int to=Math.max(0,index+Math.round(dy/step));
                    drop=index;
                    for(int i=0;i<group.getChildCount();i++){
                        View sibling=group.getChildAt(i);int k=sibling.getId()-90000;
                        if(k<0||k>=group.getChildCount()||sibling==row)continue;
                        if(k<=to && k>index)drop=Math.max(k,drop);
                        if(k>=to && k<index)drop=Math.min(k,drop);
                        sibling.setTranslationY(k<=to && k>index?-step:k>=to && k<index?step:0);
                    }
                }
                if(e.getActionMasked()==MotionEvent.ACTION_CANCEL||e.getActionMasked()==MotionEvent.ACTION_UP){
                    v.getParent().requestDisallowInterceptTouchEvent(false);
                    row.setTranslationZ(0);row.setAlpha(1);
                    ViewGroup parent=(ViewGroup)row.getParent();
                    for(int i=0;i<parent.getChildCount();i++)parent.getChildAt(i).setTranslationY(0);
                    if(drop!=index&&e.getActionMasked()==MotionEvent.ACTION_UP)send("relocate:"+index,Integer.toString(drop));
                    row=null;
                }
                return true;
            }
        });
    }

    native String privateCopy(iq.mustamsakati.rebuild.PdfOptions options);
    private void privateExport(){
        if(!ready())return;
        new Controls(panels,this).protect(stamp,mark->{stamp=mark;stampPreview();},this::exportProtected);
    }
    private void exportProtected(String mark,char[] password,int mode){
        int n=password.length;
        busy=true;
        ProgressBar progress=new ProgressBar(this);
        ((ViewGroup)findViewById(android.R.id.content)).addView(progress,new FrameLayout.LayoutParams(-2,-2,Gravity.CENTER));
        worker.execute(()->{
            String file=null;
            try{file=privateCopy(new iq.mustamsakati.rebuild.PdfOptions(password,mark));}
            catch(IOException | RuntimeException failure){ /* do not fall back to a plain file */ }
            finally{java.util.Arrays.fill(password,'\0');}
            String result=file;
            runOnUiThread(()->{
                busy=false;
                if(progress.getParent() instanceof ViewGroup)((ViewGroup)progress.getParent()).removeView(progress);
                if(isDestroyed()||isFinishing()){if(result!=null)new File(Storage.root(this),result).delete();return;}
                if(result==null)error(Words.tr("تعذّر إنشاء النسخة. راجع العلامة وطول كلمة المرور."));
                else if(mode>0)send("keep_pdf:"+(mode==2?"both":"")+(n>0?"lock":"mark"),result);
                else execute("save:"+result);
            });
        });
    }
    private native Bitmap live(int index,int value);
    private native Bitmap previewV4(int[] values);
    public void adjustPreview(int[] values,java.util.function.Consumer<Bitmap> result){
        worker.execute(()->{
            Bitmap image=previewV4(values);
            ui.post(()->{if(!isDestroyed()&&!isFinishing())result.accept(image);});
        });
    }
    private final java.util.Map<String,Bitmap> frames=new java.util.HashMap<>();
    private int group,sequence;
    private boolean sampling;
    private SeekBar tracking;
    private int wanted;
    private final EditQueue edits=new EditQueue();
    private boolean editing;
    private int accent,secondary,edge,idleFill,activeFill;
    static Bitmap pixels(int[] data,int width,int height) {
        return Bitmap.createBitmap(data,width,height,Bitmap.Config.ARGB_8888);
    }
    void beginFrames(int next) {
        if(next!=group || next==0)frames.clear();
        group=next;
    }
    void frame(String key,Bitmap image){frames.put(key,image);}
    void newSheet(){frames.clear();}
    public Bitmap image(String key){return frames.get(key);}

    // Placement and subsequent saves/prints use the same FIFO. A drag never
    // waits on file I/O and does not replace the view or reset its zoom.
    public void place(PaperView view,int sheet,int index,float x,float y){
        if(isDestroyed() || !view.isAttachedToWindow())return;
        worker.execute(()->{
            String result=dispatch(Storage.root(this).getAbsolutePath(),"place:"+sheet+","+index,x+","+y);
            if(result==null || !result.isEmpty())ui.post(()->{
                if(isDestroyed()||isFinishing())return;
                if(!busy && view.isAttachedToWindow())render(getResources().getDisplayMetrics().density);
                if(result==null)error(Words.tr("تعذّر حفظ موضع البطاقة"));else execute(result);
            });
        });
    }

    // Decode list artwork away from both the UI thread and the gesture FIFO.
    private static final ExecutorService thumbnails=Executors.newSingleThreadExecutor();
    private final android.util.LruCache<String,Bitmap> thumbnailCache=
        new android.util.LruCache<String,Bitmap>(6*1024*1024){
            @Override protected int sizeOf(String key,Bitmap b){return b.getAllocationByteCount();}
        };
    private volatile int treeGeneration;
    void bindThumbnail(ImageView view,String key){
        int generation=treeGeneration+1;
        thumbnails.execute(()->{
            if(treeGeneration>generation)return;
            File path=new File(Storage.root(this),key);
            long time=path.lastModified(),size=path.length();
            if(size<=0)return;
            String revision=key+"@"+time+"-"+size;
            Bitmap b=thumbnailCache.get(revision);
            if(b==null){
                b=android.graphics.BitmapFactory.decodeFile(path.getAbsolutePath());
                if(b==null||path.lastModified()!=time||path.length()!=size)return;
                thumbnailCache.put(revision,b);
            }
            Bitmap result=b;
            ui.post(()->{
                if(!isDestroyed() && treeGeneration==generation)view.setImageBitmap(result);
            });
        });
    }
    @Override protected void onDestroy(){
        treeGeneration+=2;
        thumbnailCache.evictAll();
        panels.close();
        super.onDestroy();
    }
    // At most one preview frame in flight. A new pointer sample supersedes older work.
    private void sample(){
        if(sampling || busy || tracking==null)return;
        final int serial=sequence,amount=wanted,index=(int)tracking.getTag();
        sampling=true;
        worker.execute(()->{
            Bitmap b=live(index,amount);
            runOnUiThread(()->{
                sampling=false;
                if(isDestroyed() || tracking==null || busy)return;
                ImageView im=findViewById(7600);
                if(b!=null && im!=null && serial==sequence)im.setImageBitmap(b);
                if(amount!=wanted || serial!=sequence)sample();
            });
        });
    }
    public void onProgressChanged(SeekBar s,int v,boolean user){
        if(!user)return;
        s.setContentDescription(Integer.toString(v));
        if(s.getId()==7601){
            ((TextView)findViewById(7602)).setText(v+"٪");
            wanted=v;
            if(tracking==s)sample();
        }else if(s.getTag() instanceof Integer){
            int control=(int)s.getTag();
            if(control!=6 && control!=7)return;
            TextView value=findViewById(control==6?7801:7802);
            int halves=(v*30+50)/100;
            String distance=halves/2+(halves%2==1?".5":"");
            if(value!=null)value.setText((control==6?distance:v/10+"."+v%10)+Words.tr(" مم"));
            PaperView page=findViewById(7800);
            if(page!=null){
                if(control==7)page.radius(v);
                else page.spacing(halves);
            }
        }
    }
    public void onStartTrackingTouch(SeekBar s){
        if(s.getId()==7601){sequence++;tracking=s;wanted=s.getProgress();}
    }
    public void onStopTrackingTouch(SeekBar s){
        sequence++;tracking=null;
        int i=(int)s.getTag();send("slider:"+i,Integer.toString(s.getProgress()));
    }
    private void rememberPalette(){
        if(findViewById(7601)==null)return;

        accent=((SeekBar)findViewById(7601)).getThumbTintList().getDefaultColor();
        int index=(int)((SeekBar)findViewById(7601)).getTag();
        int other=(index+1)%6;
        activeFill=((GradientDrawable)findViewById(7650+index).getBackground()).getColor().getDefaultColor();
        idleFill=((GradientDrawable)findViewById(7650+other).getBackground()).getColor().getDefaultColor();
        secondary=((TextView)((ViewGroup)findViewById(7650+other)).getChildAt(2)).getCurrentTextColor();
        edge=activeFill==0xff20242b?0xff30343b:0xffe1e8ed;
    }
    private boolean patch(String command){
        SeekBar seek=findViewById(7601);
        if(seek==null)return false;
        String[] fields=command.substring(1).split(":",4);
        int mode=Integer.parseInt(fields[0]),index=Integer.parseInt(fields[1]),value=Integer.parseInt(fields[2]);
        ((ImageView)findViewById(7600)).setImageBitmap(frames.get("preview.jpg"));
        seek.setTag(Integer.valueOf(index));
        seek.setProgress(value);
        ((TextView)findViewById(7602)).setText(value+"٪");
        ((TextView)findViewById(7603)).setText(Words.tr(fields[3]));
        int dp=Math.round(getResources().getDisplayMetrics().density);
        for(int i=0;findViewById(7610+i)!=null && i<20;i++){
            ((GradientDrawable)findViewById(7610+i).getBackground()).setStroke(i==mode?2*dp:dp,i==mode?accent:edge);
            ((TextView)findViewById(7630+i)).setTextColor(i==mode?accent:secondary);
        }
        for(int i=0;i<6;i++){
            ViewGroup tile=findViewById(7650+i);
            ((GradientDrawable)tile.getBackground()).setColor(i==index?activeFill:idleFill);
            ((ImageView)tile.getChildAt(0)).setColorFilter(i==index?accent:secondary);
            ((TextView)tile.getChildAt(2)).setTextColor(i==index?accent:secondary);
        }
        return true;
    }
    public boolean onTouch(View v,MotionEvent e){
        if(!(v instanceof ImageView))return false;
        ImageView im=(ImageView)v;
        if(im.getDrawable()==null)return false;
        float[] p={e.getX(),e.getY()};
        android.graphics.Matrix m=new android.graphics.Matrix();
        if(!im.getImageMatrix().invert(m))return false;
        m.mapPoints(p);
        float x=p[0]/im.getDrawable().getIntrinsicWidth(),y=p[1]/im.getDrawable().getIntrinsicHeight();
        switch(e.getActionMasked()){
            case MotionEvent.ACTION_DOWN:
                if("maskpoint".equals(v.getTag())){
                    ax=(int)e.getX();ay=(int)e.getY();
                    box=new android.graphics.drawable.GradientDrawable();
                    box.setColor(0xce000000);
                    box.setStroke(3,0xff8ab9ff);
                    v.getOverlay().add(box);
                }
                x0=x;y0=y;v.getParent().requestDisallowInterceptTouchEvent(true);break;
            case MotionEvent.ACTION_MOVE:
                if(box!=null)box.setBounds(Math.min(ax,(int)e.getX()),Math.min(ay,(int)e.getY()),Math.max(ax,(int)e.getX()),Math.max(ay,(int)e.getY()));
                break;
            case MotionEvent.ACTION_UP:
                send((String)v.getTag(),x0+","+y0+","+x+","+y);
            case MotionEvent.ACTION_CANCEL: if(box!=null){v.getOverlay().remove(box);box=null;} v.getParent().requestDisallowInterceptTouchEvent(false);break;
        }
        return true;
    }
    // Decode large card artwork and the launcher icon close to their display size.
    static void artwork(ImageView view,int id,int target,int source){
        android.graphics.BitmapFactory.Options opts=new android.graphics.BitmapFactory.Options();
        opts.inSampleSize=1;
        while(source/(opts.inSampleSize*2)>=target)opts.inSampleSize*=2;
        view.setImageBitmap(android.graphics.BitmapFactory.decodeResource(view.getResources(),id,opts));
    }
    void feedback(View v) {
        if(v.getTag() instanceof String t&&t.startsWith("drag:"))reorder(v,Integer.parseInt(t.substring(5)));
        android.graphics.drawable.GradientDrawable mask = new android.graphics.drawable.GradientDrawable();
        mask.setColor(0xffffffff);
        mask.setCornerRadius(11f*getResources().getDisplayMetrics().density);
        v.setForeground(new android.graphics.drawable.RippleDrawable(android.content.res.ColorStateList.valueOf(0x354e8af9),null,mask));
    }
    // Called by Rust when a native view tree is complete.
    void present(View tree,ScrollView view,EditText input,boolean preserve,boolean secure,boolean dark){
        field=input;scrollView=view;
        if(secure || (input!=null && (input.getInputType()&0x80)!=0))getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_SECURE);
        int flags=dark?0:24;
        if(lastBars!=flags){
            int color=dark?0xff000000:0xffeef3fb;
            getWindow().setStatusBarColor(color);
            getWindow().setNavigationBarColor(color);
            getWindow().setNavigationBarContrastEnforced(false);
            getWindow().setBackgroundDrawable(new android.graphics.drawable.ColorDrawable(color));
            WindowInsetsController bars=getWindow().getDecorView().getWindowInsetsController();
            if(bars!=null)bars.setSystemBarsAppearance(flags,24);
            lastBars=flags;
        }
        treeGeneration++;
        Words.localize(tree);setContentView(tree);stampPreview();
        rememberPalette();
        if(preserve && view!=null && scroll!=0){int top=scroll;view.post(()->view.scrollTo(0,top));}
    }
    public boolean ready(){return !busy;}
    public void send(String tag,String data){
        if(isDestroyed())return;
        if(busy){
            if(editing)edits.offer(tag,data);
            return;
        }
        editing=EditQueue.local(tag);
        if(tag.equals("preview")||tag.equals("backhome"))stamp="";
        final long started=SystemClock.elapsedRealtime();
        busy=true;scroll=scrollView==null?0:scrollView.getScrollY();
        final Runnable show=()->{
            if(isDestroyed()||!busy)return;
            if(spinner==null)spinner=new ProgressBar(this);
            if(spinner.getParent()==null)((ViewGroup)findViewById(android.R.id.content)).addView(spinner,new FrameLayout.LayoutParams(-2,-2,Gravity.CENTER));
        };
        ui.postDelayed(show,190);
        worker.execute(()->{
            String command=dispatch(Storage.root(this).getAbsolutePath(),tag,data);
            runOnUiThread(()->{
                busy=false;ui.removeCallbacks(show);
                if(spinner!=null && spinner.getParent() instanceof ViewGroup)((ViewGroup)spinner.getParent()).removeView(spinner);
                if(isDestroyed()||isFinishing())return;
                boolean patch=command!=null && command.startsWith("#");
                boolean stay=findViewById(7800)!=null && command!=null &&
                    (tag.equals("slider:7") && command.isEmpty() ||
                    command.startsWith("save:") || command.startsWith("print:") ||
                    command.startsWith("view:") || command.startsWith("share:"));
                if(command!=null&&(command.startsWith("dialog:")||command.startsWith("overview:")||
                  (command.isEmpty() && (tag.equals("scan_flags")||tag.equals("profile_store")||tag.equals("profile_save")||tag.equals("profile_delete")))||
                  (command.startsWith("toast:") && tag.equals("default_look"))))stay=true;
                if(!stay && (!patch || !patch(command)))render(getResources().getDisplayMetrics().density);
                boolean wasEditing=editing;
                editing=false;
                if(command==null||command.startsWith("dialog:"))edits.clear();
                if(!patch && command!=null&&!command.isEmpty())execute(command);
                if(wasEditing || tag.startsWith("quickedit:") || tag.equals("preview") || tag.equals("capture"))
                    android.util.Log.i("StudioTiming",tag.split(":")[0]+" ready_ms="+(SystemClock.elapsedRealtime()-started));
                if(busy)return;
                EditQueue.Action next=edits.poll();
                if(next!=null){send(next.tag(),next.data());return;}
                if(deferredResult!=null){Runnable result=deferredResult;deferredResult=null;result.run();}
            });
        });
    }
    private void error(String message){Toast.makeText(this,Words.message(message),Toast.LENGTH_LONG).show();}
    private void execute(String command){
        String[] parts=command.split(":",2);
        String name=parts.length==2?parts[1]:"";
        try{
            switch(parts[0]){
            case "dialog":new Controls(panels,this).open(name);break;
            case "overview":new Sheets(this,name).show();break;
            case "single":openPhotos(true);break;
            case "proof":{
                CropImage canvas=findViewById(7600);
                Bitmap proof=frames.remove("proof");
                if(canvas!=null && proof!=null)canvas.proof(proof);
                break;
            }
            case "toast": error(name);break;
            case "exit":finish();break;
            case "camera":{
                target=name;
                if(checkSelfPermission(android.Manifest.permission.CAMERA)==android.content.pm.PackageManager.PERMISSION_GRANTED)
                    startActivityForResult(new Intent(this,Scanner.class),5);
                else requestPermissions(new String[]{android.Manifest.permission.CAMERA},72);
                break;
            }
            case "external":{
                target=name;
                Uri uri=Transfer.uri(name);
                Intent i=new Intent(MediaStore.ACTION_IMAGE_CAPTURE).putExtra(MediaStore.EXTRA_OUTPUT,uri);
                i.setClipData(ClipData.newRawUri("output",uri));
                i.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION|Intent.FLAG_GRANT_READ_URI_PERMISSION);
                startActivityForResult(i,1);break;
            }
            case "images":openPhotos(false);break;
            case "photo":savePhoto(name);break;
            case "open":{
                Intent i=new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*");
                startActivityForResult(i,3);break;
            }
            case "save":{
                target=name;
                String mime=name.endsWith(".pdf")?"application/pdf":name.endsWith(".jpg")?"image/jpeg":"application/octet-stream";
                startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                    .setType(mime).putExtra(Intent.EXTRA_TITLE,name),4);break;
            }
            case "view":
                startActivity(new Intent(Intent.ACTION_VIEW).setDataAndType(Transfer.uri(name),"application/pdf")
                   .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));break;
            case "share":
                startActivity(Intent.createChooser(new Intent(Intent.ACTION_SEND).setType("application/pdf")
                    .putExtra(Intent.EXTRA_STREAM,Transfer.uri(name)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION),null));break;
            case "print":SystemPrint.start(this,name);break;
            case "auth":authenticate();break;
            }
        }catch(Exception e){authenticating=false;error(Words.tr("لم تتوفر هذه الخدمة على الجهاز"));}
    }
    // Photo Picker grants access only to the user's selection. On Android 12L
    // try the backported picker, then ask the installed gallery to pick images.
    private void openPhotos(boolean single){
        Intent pick=new Intent("android.provider.action.PICK_IMAGES").setType("image/*");
        int limit=Build.VERSION.SDK_INT>=33 ? MediaStore.getPickImagesMaxLimit() : 100;
        if(!single)pick.putExtra("android.provider.extra.PICK_IMAGES_MAX",limit);
        if(!single && Build.VERSION.SDK_INT>=35)pick.putExtra("android.provider.extra.PICK_IMAGES_IN_ORDER",true);
        try{startActivityForResult(pick,2);return;}
        catch(ActivityNotFoundException | SecurityException ignored){}
        Intent gallery=new Intent(Intent.ACTION_PICK).setDataAndType(MediaStore.Images.Media.EXTERNAL_CONTENT_URI,"image/*")
                .putExtra(Intent.EXTRA_ALLOW_MULTIPLE,!single);
        try{startActivityForResult(gallery,2);}
        catch(ActivityNotFoundException | SecurityException unavailable){
            send("cancel","");error(Words.tr("لا يتوفر تطبيق استوديو لاختيار الصور على هذا الجهاز"));
        }
    }
    // Only the explicit gallery export writes to the shared Pictures folder.
    // Keep incomplete images hidden and remove a pending row on an IO error.
    private void savePhoto(String name){
        if(!name.matches("export[0-9]+[.]jpg"))return;
        busy=true;
        worker.execute(()->{
            ContentResolver resolver=getContentResolver();
            ContentValues values=new ContentValues();
            values.put(MediaStore.MediaColumns.DISPLAY_NAME,"Mustamsakati-"+name.substring(6));
            values.put(MediaStore.MediaColumns.MIME_TYPE,"image/jpeg");
            values.put(MediaStore.MediaColumns.RELATIVE_PATH,Environment.DIRECTORY_PICTURES+"/Mustamsakati");
            values.put(MediaStore.MediaColumns.IS_PENDING,1);
            Uri uri=null;
            boolean done=false;
            try{
                uri=resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI,values);
                if(uri==null)throw new IOException();
                try(InputStream in=new FileInputStream(new File(Storage.root(this),name));OutputStream out=resolver.openOutputStream(uri,"w")){
                    if(out==null)throw new IOException();
                    copy(in,out,Long.MAX_VALUE);
                }
                values.clear();values.put(MediaStore.MediaColumns.IS_PENDING,0);
                done=resolver.update(uri,values,null,null)>0;
            }catch(Exception ignored){}
            if(!done && uri!=null)try{resolver.delete(uri,null,null);}catch(Exception ignored){}
            final boolean ok=done;
            runOnUiThread(()->{busy=false;send(ok?"saved":"io_error",name);});
        });
    }
    @Override public void onRequestPermissionsResult(int id,String[] permissions,int[] results){
        super.onRequestPermissionsResult(id,permissions,results);
        if(id!=72)return;
        if(results.length>0 && results[0]==android.content.pm.PackageManager.PERMISSION_GRANTED)
            startActivityForResult(new Intent(this,Scanner.class),5);
        else {send("cancel",target);error(Words.tr("يلزم إذن الكاميرا للتصوير. يمكنك استخدام المعرض."));}
    }
    private boolean authenticating;
    private void authenticate(){
        authenticating=true;
        int flags=android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG|
            android.hardware.biometrics.BiometricManager.Authenticators.DEVICE_CREDENTIAL;
        new android.hardware.biometrics.BiometricPrompt.Builder(this).setTitle(Words.tr("مستمسكاتي")).setAllowedAuthenticators(flags).build()
            .authenticate(new CancellationSignal(),getMainExecutor(),new android.hardware.biometrics.BiometricPrompt.AuthenticationCallback(){
                public void onAuthenticationSucceeded(android.hardware.biometrics.BiometricPrompt.AuthenticationResult r){authenticating=false;deferredResult=afterAuth;afterAuth=null;send("authenticated","");}
                public void onAuthenticationError(int id,CharSequence msg){authenticating=false;error(msg.toString());}
            });
    }
    protected void onActivityResult(int request,int status,Intent data){
        super.onActivityResult(request,status,data);
        if(busy){deferredResult=()->receive(request,status,data);return;}
        receive(request,status,data);
    }
    private void receive(int request,int status,Intent data){
        if(authenticating){afterAuth=()->receive(request,status,data);return;}
        if(request==5){
            if(status==RESULT_FIRST_USER){execute("external:"+target);return;}
            java.util.ArrayList<String> pages=data==null?null:data.getStringArrayListExtra("pages");
            if(status==RESULT_OK && pages!=null && !pages.isEmpty())send("capture",String.join(",",pages));
            else send("cancel",target);
            return;
        }
        if(request==1){
            if(target.matches("capture[0-9]+[.]jpg"))revokeUriPermission(Transfer.uri(target),3);
            send(status==RESULT_OK?"capture":"cancel",target);return;
        }
        if(status!=RESULT_OK||data==null){send("cancel",target);return;}
        ClipData clip=data.getClipData();
        int count=clip==null?1:clip.getItemCount();
        String name=target;
        busy=true;
        worker.execute(()->{
            java.util.ArrayList<File> pending=new java.util.ArrayList<>();
            try{
                StringBuilder paths=new StringBuilder();
                for(int i=0;i<count;i++){
                    Uri uri=clip==null?data.getData():clip.getItemAt(i).getUri();
                    if(uri==null||!"content".equals(uri.getScheme())||getPackageName().concat(".transfer").equals(uri.getAuthority()))throw new IOException();
                    if(request==4){
                        try(InputStream in=new FileInputStream(new File(Storage.root(this),name));OutputStream out=getContentResolver().openOutputStream(uri,"wt")){copy(in,out,Long.MAX_VALUE);}
                    }else{
                        File f=File.createTempFile("inbox",".tmp",Storage.root(this));pending.add(f);
                        try(InputStream in=getContentResolver().openInputStream(uri);OutputStream out=new FileOutputStream(f)){copy(in,out,request==2?48L<<20:2048L<<20);}
                        if(i!=0)paths.append(',');paths.append(f.getName());
                    }
                }
                runOnUiThread(()->{busy=false;send(request==4?"saved":request==2?"import":"restore_file",request==4?name:paths.toString());});
            }catch(Exception e){for(File f:pending)f.delete();runOnUiThread(()->{busy=false;send("io_error",name);});}
        });
    }
    static void copy(InputStream in,OutputStream out,long limit)throws IOException{
        byte[] buf=new byte[32768];int n;
        while((n=in.read(buf))!=-1){limit-=n;if(limit<0)throw new IOException();out.write(buf,0,n);}
    }
}
