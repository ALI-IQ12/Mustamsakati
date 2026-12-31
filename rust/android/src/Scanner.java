package iq.mustamsakati.paperstable;

import android.app.Activity;
import android.content.Intent;
import android.graphics.*;
import android.hardware.Camera;
import android.os.*;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

// Lifecycle and camera driver. Rust constructs this screen and interprets the luma frames.
// Only explicit shutter presses create a file. Unaccepted pages stay in private storage.
@SuppressWarnings("deprecation")
public final class Scanner extends Activity implements View.OnClickListener,TextureView.SurfaceTextureListener {
    final StudioSheet.Owner panels=new StudioSheet.Owner(this);
    void panelStyle(int[] colors,int font){panels.set(colors,font);}
    static {System.loadLibrary("mustamsakati");}
    private native int setup(float density);
    private native float[] measure(byte[] data,int width,int height,int rotation,int mode);
    private final ArrayList<String> files=new ArrayList<>();
    private final ExecutorService vision=Executors.newSingleThreadExecutor();
    private final HandlerThread driver=new HandlerThread("lens");
    private Handler hardware;
    private Camera camera;
    private TextureView preview;
    private FrameLayout frame;
    private Guide guide;
    private TextView count,status;
    private volatile boolean active,exposing,measuring;
    private boolean accepted;
    private int mode,rotation;
    private long nextFrame;
    private int token;
    private native double score(int[] sample,int w,int h);
    private boolean auto,armed=true;
    private volatile boolean burst;
    private float[] anchor;
    private int stable,away,remaining;
    private double bestScore;
    private byte[] best;
    private final String[] ADVICE={Words.tr("أظهر حواف المستمسك الأربع"),Words.tr("الإضاءة ضعيفة · شغّل المصباح"),Words.tr("خفّف انعكاس الضوء"),Words.tr("ثبّت الهاتف للتركيز"),Words.tr("جاهز للالتقاط")};
    private void observe(float[] points){
        if(!active || exposing || panels.active() || isFinishing())return;
        // Smooth the overlay only. Raw coordinates still drive steady capture.
        float[] drawn=points.clone();
        if(guide.points!=null && guide.points[0]>=3 && points[0]>=3) {
            float jump=0;
            for(int i=1;i<9;i++)jump=Math.max(jump,Math.abs(points[i]-guide.points[i]));
            float mix=jump<.012f?.25f:jump<.055f?.68f:1;
            for(int i=1;i<9;i++)drawn[i]=guide.points[i]+mix*(points[i]-guide.points[i]);
        }
        guide.points=drawn;
        guide.invalidate();
        status.setText(ADVICE[(int)points[0]]);
        if(!auto)return;
        if(points[0]!=4){
            stable=0;
            if(points[0]==0 && ++away>=4){armed=true;anchor=null;}
            return;
        }
        away=0;
        float delta=0;
        if(anchor!=null)for(int i=1;i<9;i++)delta=Math.max(delta,Math.abs(points[i]-anchor[i]));
        if(anchor==null || delta>.025f){
            if(delta>.13f)armed=true;
            stable=0;anchor=points;
        }
        if(!armed){status.setText(Words.tr("حرّك الورقة قبل التقاط الصفحة التالية"));return;}
        status.setText(Words.tr("ثبّت الهاتف · ")+Math.min(100,++stable*20)+"٪");
        if(stable>=5)take();
    }
    private double clarity(byte[] jpg){
        BitmapFactory.Options o=new BitmapFactory.Options();
        o.inSampleSize=4;
        Bitmap bm=BitmapFactory.decodeByteArray(jpg,0,jpg.length,o);
        if(bm==null)return -1;
        int w=bm.getWidth(),h=bm.getHeight();
        int[] sample=new int[w*h];
        bm.getPixels(sample,0,w,0,0,w,h);
        bm.recycle();
        return score(sample,w,h);
    }
    private float d;

    void defaults(boolean steady,boolean three){
        View body=findViewById(android.R.id.content);
        if(steady)onClick(body.findViewWithTag("steady"));
        if(three)onClick(body.findViewWithTag("best"));
        Words.localize(body);
    }
    @Override public void onCreate(Bundle state){
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON|WindowManager.LayoutParams.FLAG_SECURE);
        getWindow().setStatusBarColor(Color.BLACK);
        getWindow().setNavigationBarColor(Color.BLACK);
        d=getResources().getDisplayMetrics().density;
        getWindow().getDecorView();
        Storage.insets(this);
        mode=setup(d);
        if(mode<0){finish();return;}
        WindowInsetsController bars=getWindow().getDecorView().getWindowInsetsController();
        if(bars!=null)bars.setSystemBarsAppearance(0,24);
        driver.start();
        hardware=new Handler(driver.getLooper());
        frame=findViewById(7401);
        count=findViewById(7403);
        status=findViewById(7402);
        preview=new TextureView(this);
        guide=new Guide();
        frame.addView(preview);
        frame.addView(guide);
        preview.setSurfaceTextureListener(this);
        preview.setOnTouchListener((v,e)->{
            if(e.getActionMasked()==MotionEvent.ACTION_UP)focusAt(e.getX()/v.getWidth(),e.getY()/v.getHeight());
            return true;
        });
        if(state!=null){
            ArrayList<String> saved=state.getStringArrayList("pages");
            if(saved!=null)files.addAll(saved);
        }
        update();
    }
    @Override protected void onSaveInstanceState(Bundle b){
        super.onSaveInstanceState(b);
        b.putStringArrayList("pages",new ArrayList<>(files));
    }
    void feedback(View v){
        v.setOnTouchListener((view,e)->{
            view.setAlpha(e.getActionMasked()==MotionEvent.ACTION_DOWN?.55f:1f);
            return false;
        });
    }
    private void update(){
        if(mode==1){
            count.setText(Words.tr("الصفحة ")+(files.size()+1));
            findViewById(7405).setAlpha(files.isEmpty()?.4f:1f);
            findViewById(7406).setAlpha(files.isEmpty()?.5f:1f);
        }
    }
    @Override protected void onResume(){
        super.onResume();
        active=true;
        if(preview!=null && preview.isAvailable()) open(preview.getSurfaceTexture());
    }
    @Override protected void onPause(){
        active=false;
        armed=false;stable=0;anchor=null;
        if(hardware!=null)hardware.post(this::release);
        super.onPause();
    }
    private void release(){
        Camera c=camera;
        camera=null;best=null;remaining=0;
        token++;
        if(c!=null){
            try{c.setPreviewCallback(null);c.stopPreview();}catch(RuntimeException ignored){}
            c.release();
        }
        exposing=false;
    }
    @Override protected void onDestroy(){
        if(hardware!=null){hardware.post(vision::shutdown);driver.quitSafely();}
        else vision.shutdown();
        if(isFinishing() && !accepted)for(String n:files)new File(Storage.root(this),n).delete();
        panels.close();
        super.onDestroy();
    }
    @Override public void onSurfaceTextureAvailable(SurfaceTexture s,int w,int h){open(s);}
    @Override public void onSurfaceTextureSizeChanged(SurfaceTexture s,int w,int h){}
    @Override public void onSurfaceTextureUpdated(SurfaceTexture s){}
    @Override public boolean onSurfaceTextureDestroyed(SurfaceTexture s){hardware.post(this::release);return true;}

    private static Camera.Size choose(List<Camera.Size> options,int limit,double aspect){
        Camera.Size best=options.get(0);
        double score=Double.MAX_VALUE;
        for(Camera.Size s:options){
            int area=s.width*s.height;
            double cost=(area>limit?10:0)+Math.abs(Math.log(area/(double)limit))+
                Math.abs(s.width/(double)s.height-aspect)*5;
            if(cost<score){best=s;score=cost;}
        }
        return best;
    }
    private void open(SurfaceTexture surface){
        hardware.post(()->{
            if(!active || camera!=null || surface.isReleased())return;
            try{
                Camera.CameraInfo info=new Camera.CameraInfo();
                int index=0;
                for(;index<Camera.getNumberOfCameras();index++){
                    Camera.getCameraInfo(index,info);
                    if(info.facing==Camera.CameraInfo.CAMERA_FACING_BACK)break;
                }
                if(index>=Camera.getNumberOfCameras())throw new IOException();
                camera=Camera.open(index);
                Camera.Parameters p=camera.getParameters();
                rotation=info.orientation;
                camera.setDisplayOrientation(rotation);
                p.setRotation(rotation);
                Camera.Size still=choose(p.getSupportedPictureSizes(),12582912,4./3.);
                Camera.Size live=choose(p.getSupportedPreviewSizes(),1280*960,still.width/(double)still.height);
                p.setPictureSize(still.width,still.height);
                p.setPreviewSize(live.width,live.height);
                p.setPreviewFormat(ImageFormat.NV21);
                p.setJpegQuality(96);
                if(p.getSupportedFocusModes().contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE))
                    p.setFocusMode(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE);
                camera.setParameters(p);
                surface.setDefaultBufferSize(live.width,live.height);
                camera.setPreviewTexture(surface);
                float ratio=rotation%180==0 ? live.width/(float)live.height : live.height/(float)live.width;
                runOnUiThread(()->{
                    if(!active)return;
                    int fw=frame.getWidth(),fh=frame.getHeight();
                    int w=Math.min(fw,Math.round(fh*ratio)),h=Math.min(fh,Math.round(fw/ratio));
                    preview.setLayoutParams(new FrameLayout.LayoutParams(w,h,Gravity.CENTER));
                    guide.setLayoutParams(new FrameLayout.LayoutParams(w,h,Gravity.CENTER));
                });
                camera.setPreviewCallbackWithBuffer((bytes,c)->{
                    long now=SystemClock.elapsedRealtime();
                    if(bytes==null || c!=camera)return;
                    if(!active || exposing || measuring || now<nextFrame){c.addCallbackBuffer(bytes);return;}
                    measuring=true;
                    nextFrame=now+180;
                    final int angle=rotation;
                    if(vision.isShutdown()){measuring=false;return;}
                    vision.execute(()->{
                        try{
                            float[] result=measure(bytes,live.width,live.height,angle,mode);
                            if(result!=null)runOnUiThread(()->observe(result));
                        }finally{
                            measuring=false;
                            hardware.post(()->{if(active && c==camera)c.addCallbackBuffer(bytes);});
                        }
                    });
                });
                for(int i=0;i<3;i++)camera.addCallbackBuffer(new byte[live.width*live.height*3/2+64]);
                camera.startPreview();
            }catch(Exception e){
                android.util.Log.w("Scanner","Unable to open device",e);
                release();
                runOnUiThread(()->{
                    if(!active)return;
                    if(files.isEmpty()){setResult(RESULT_FIRST_USER);finish();}
                    else status.setText(Words.tr("تعذّر فتح الكاميرا. اضغط تم لحفظ الصفحات."));
                });
            }
        });
    }
    private void focus(){focusAt(.5f,.5f);}
    private void focusAt(float u,float v){
        hardware.post(()->{
            if(camera==null || exposing)return;
            try{
                camera.cancelAutoFocus();
                Camera.Parameters p=camera.getParameters();
                if(p.getMaxNumFocusAreas()>0){
                    float x=rotation==90?v:rotation==270?1-v:rotation==180?1-u:u;
                    float y=rotation==90?1-u:rotation==270?u:rotation==180?1-v:v;
                    int a=Math.min(870,Math.max(-870,Math.round(x*2000)-1000));
                    int b=Math.min(870,Math.max(-870,Math.round(y*2000)-1000));
                    List<Camera.Area> areas=java.util.Collections.singletonList(new Camera.Area(new Rect(a-125,b-125,a+125,b+125),1000));
                    p.setFocusAreas(areas);
                    if(p.getMaxNumMeteringAreas()>0)p.setMeteringAreas(areas);
                    camera.setParameters(p);
                }
                camera.autoFocus((ok,c)->{if(c==camera&&!exposing)try{c.cancelAutoFocus();}catch(RuntimeException ignored){}});
            }catch(RuntimeException ignored){}
        });
    }
    private void flash(View v){
        hardware.post(()->{
            if(camera==null || exposing)return;
            try{
                Camera.Parameters p=camera.getParameters();
                boolean on=!Camera.Parameters.FLASH_MODE_TORCH.equals(p.getFlashMode());
                if(p.getSupportedFlashModes()==null || !p.getSupportedFlashModes().contains("torch"))throw new IllegalStateException();
                p.setFlashMode(on?"torch":"off");
                camera.setParameters(p);
                runOnUiThread(()->((ImageView)v).setColorFilter(on?0xffffd860:Color.WHITE));
            }catch(Exception e){runOnUiThread(()->status.setText(Words.tr("المصباح غير متاح")));}
        });
    }
    private void retry(){
        exposing=false;
        token++;
        if(camera!=null)try{camera.startPreview();}catch(RuntimeException ignored){}
        runOnUiThread(()->status.setText(Words.tr("تعذّر الالتقاط. حاول مجددًا.")));
    }
    private void take(){
        if(exposing)return;
        exposing=true;armed=false;stable=0;
        status.setText(Words.tr("جارٍ التقاط الصورة…"));
        hardware.post(()->{
            if(camera==null || !active){exposing=false;return;}
            remaining=burst?3:1;
            best=null;bestScore=-1;
            shoot();
        });
    }
    private void shoot(){
            if(!active || camera==null || !exposing)return;
            final int seq=++token;
            hardware.postDelayed(()->{if(token==seq && exposing)retry();},6500);
            try{
                camera.takePicture(null,null,(jpg,source)->{
                    if(seq!=token || camera!=source || !active)return;
                    if(jpg==null || jpg.length==0){retry();return;}
                    if(mode==1 || remaining>1)try{source.startPreview();}catch(RuntimeException ignored){}
                    byte[] selected=jpg;
                    if(burst){
                        double strength=clarity(jpg);
                        if(best==null || strength>bestScore){best=jpg;bestScore=strength;}
                        if(--remaining>0){
                            int next=4-remaining;
                            runOnUiThread(()->status.setText(Words.tr("اختيار الأوضح · ")+next+" / 3"));
                            hardware.postDelayed(()->{if(seq==token)shoot();},240);
                            return;
                        }
                        selected=best;best=null;
                    }
                    File f=null;
                    try{
                        if(jpg==null || jpg.length==0)throw new IOException();
                        f=File.createTempFile("capture",".jpg",Storage.root(this));
                        try(FileOutputStream out=new FileOutputStream(f)){out.write(selected);}
                    }catch(IOException ex){if(f!=null)f.delete();retry();return;}
                    final File photo=f;
                    token++;

                    runOnUiThread(()->{
                        if(!active || isFinishing()){photo.delete();exposing=false;return;}
                        files.add(photo.getName());
                        exposing=false;
                        if(mode!=1){complete();return;}
                        update();
                        status.setText(Words.tr("حُفظت الصفحة ")+files.size()+Words.tr(" · التقط التالية أو اضغط تم"));
                    });
                });
            }catch(RuntimeException e){retry();}
    }
    private void complete(){
        if(files.isEmpty() || exposing)return;
        accepted=true;
        setResult(RESULT_OK,new Intent().putStringArrayListExtra("pages",files));
        finish();
    }
    @Override public void onBackPressed(){
        if(exposing)return;
        if(files.isEmpty()){finish();return;}
        if(panels.active())return;
        stable=0;anchor=null;
        StudioSheet p=new StudioSheet(panels,R.drawable.camera,"الصفحات المصوّرة");
        p.note(Words.tr("لديك ")+files.size()+Words.tr(" من الصفحات المصوّرة"));
        p.action(R.drawable.check_check,Words.tr("حفظ الصفحات"),()->p.commit(this::complete));
        p.action(R.drawable.camera,Words.tr("متابعة التصوير"),p::dismiss);
        p.add(p.button(Words.tr("تجاهل"),p.tint(p.s.danger,25),p.s.danger,()->p.confirm(
            R.drawable.trash_2,"تجاهل الصفحات؟",Words.tr("ستُحذف اللقطات غير المحفوظة."),"تجاهل",true,()->p.commit(this::finish))),10);
        p.show();
    }
    @Override public void onClick(View v){
        if(exposing)return;
        switch((String)v.getTag()){
            case "steady":
                auto=!auto;armed=true;stable=0;anchor=null;
                ((TextView)v).setText(auto?Words.tr("الثبات · مفعّل"):Words.tr("التقاط عند الثبات"));
                ((TextView)v).setTextColor(auto?0xff6ff4c6:0xffdce8ff);
                break;
            case "best":
                burst=!burst;
                ((TextView)v).setText(burst?Words.tr("ثلاث لقطات · مفعّل"):Words.tr("الأوضح من ثلاث"));
                ((TextView)v).setTextColor(burst?0xff6ff4c6:0xffdce8ff);
                break;
            case "flash":flash(v);break;
            case "focus":focus();break;
            case "external":setResult(RESULT_FIRST_USER);finish();break;
            case "close":onBackPressed();break;
            case "shutter":take();break;
            case "drop":
                if(!files.isEmpty()){
                    new File(Storage.root(this),files.remove(files.size()-1)).delete();
                    update();
                }
                break;
            case "finish":complete();break;
        }
    }
    private final class Guide extends View{
        private final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Path path=new Path();
        float[] points;
        Guide(){super(Scanner.this);}
        @Override protected void onDraw(Canvas c){
            float w=getWidth(),h=getHeight();
            p.setStyle(Paint.Style.STROKE);
            p.setStrokeWidth(2*d);
            if(points==null || points[0]<3){
                float ratio=mode==2?1.586f:.707f;
                float u=Math.min(.88f*w,.9f*h*ratio)/2f, v=u/ratio;
                p.setStrokeWidth(4*d);p.setColor(0xc4071c33);
                c.drawRoundRect(w/2-u,h/2-v,w/2+u,h/2+v,10*d,10*d,p);
                p.setStrokeWidth(2*d);p.setColor(0xf0ffffff);
                c.drawRoundRect(w/2-u,h/2-v,w/2+u,h/2+v,10*d,10*d,p);
                return;
            }
            int color=points[0]==4?0xff69f0c5:0xffffc963;
            path.reset();
            path.moveTo(points[1]*w,points[2]*h);
            for(int i=3;i<9;i+=2)path.lineTo(points[i]*w,points[i+1]*h);
            path.close();
            p.setStrokeJoin(Paint.Join.ROUND);
            p.setStrokeWidth(4.6f*d);p.setColor(0xff071c33);c.drawPath(path,p);
            p.setStrokeWidth(2.3f*d);p.setColor(color);c.drawPath(path,p);
            p.setStyle(Paint.Style.FILL);
            for(int i=1;i<9;i+=2){
                p.setColor(0xff071c33);c.drawCircle(points[i]*w,points[i+1]*h,6*d,p);
                p.setColor(color);c.drawCircle(points[i]*w,points[i+1]*h,4*d,p);
            }
        }
    }
}
