package iq.mustamsakati.paperstable;

import static org.junit.Assert.*;
import android.content.ContextWrapper;
import android.graphics.*;
import android.view.*;
import android.widget.FrameLayout;
import java.io.*;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=34,qualifiers="mdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class CanvasTest {
    static final class Surface extends ContextWrapper implements CanvasEvents {
        int commits,reads,expectedIndex;
        boolean detailed;
        float x,y;
        Surface(){super(RuntimeEnvironment.getApplication());}
        public boolean ready(){return true;}
        public Bitmap image(String key){
            reads++;
            Bitmap b=Bitmap.createBitmap(342,216,Bitmap.Config.ARGB_8888);
            int index=Integer.parseInt(key.substring(5));
            b.eraseColor(new int[]{Color.BLUE,Color.GREEN,0xff1d6480,0xffecae51}[index]);
            if(detailed){
                Canvas c=new Canvas(b);Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
                int[] palette={0xffb8d7e8,0xffbfe6d6,0xff1d6480,0xffecae51};
                c.drawColor(palette[index]);
                p.setColor(index==2?Color.WHITE:0xff26405b);
                p.setTextSize(26);p.setFakeBoldText(true);
                c.drawText("SAMPLE  0"+(index+1),24,44,p);
                p.setAlpha(155);
                for(int row=0;row<4;row++)c.drawRoundRect(24,76+row*27,138-row*9,84+row*27,4,4,p);
                c.drawCircle(255,90,30,p);
                c.drawRoundRect(199,130,310,176,24,24,p);
            }
            return b;
        }
        public void place(PaperView view,int sheet,int index,float x,float y){
            assertEquals(2,sheet);assertEquals(expectedIndex,index);
            commits++;this.x=x;this.y=y;
        }
        public void send(String tag,String data){fail(tag);}
    }
    private static float[] plan(){
        return new float[]{210,297,3.2f,3,.4f,4,6,
            108,8,85.6f,53.98f,0,108,8,
            16.4f,8,85.6f,53.98f,1,16.4f,8};
    }
    private static void attach(View v,int w,int h){
        FrameLayout parent=new FrameLayout(v.getContext());
        parent.addView(v);
        int exact=View.MeasureSpec.EXACTLY;
        parent.measure(View.MeasureSpec.makeMeasureSpec(w,exact),View.MeasureSpec.makeMeasureSpec(h,exact));
        parent.layout(0,0,w,h);
    }
    private static Bitmap render(View v,String name)throws Exception{
        Bitmap b=Bitmap.createBitmap(v.getWidth(),v.getHeight(),Bitmap.Config.ARGB_8888);
        v.draw(new Canvas(b));
        String dir=System.getenv("RUNNER_TEMP");
        if(dir!=null){
            File out=new File(dir,"canvas-checks");out.mkdirs();
            try(FileOutputStream stream=new FileOutputStream(new File(out,name+".png"))){
                assertTrue(b.compress(Bitmap.CompressFormat.PNG,100,stream));
            }
        }
        return b;
    }
    private void touch(View view,int action,float x,float y){
        MotionEvent e=MotionEvent.obtain(10,40,action,x,y,0);
        try{assertTrue(view.dispatchTouchEvent(e));}finally{e.recycle();}
    }
    @Test public void followsFingerBeforeReleaseAndCommitsOnce()throws Exception{
        Surface surface=new Surface();
        PaperView view=new PaperView(surface);
        view.configure(plan(),2);
        attach(view,840,1188);
        Bitmap start=render(view,"01-guide");
        assertEquals(Color.BLUE,start.getPixel(600,120));
        assertEquals(Color.GREEN,start.getPixel(200,120));
        assertTrue(Color.red(start.getPixel(422,32))<200);
        touch(view,MotionEvent.ACTION_DOWN,600,120);
        touch(view,MotionEvent.ACTION_MOVE,600,560);
        Bitmap mid=render(view,"02-drag");
        assertEquals(Color.WHITE,mid.getPixel(600,120));
        assertEquals(Color.BLUE,mid.getPixel(600,560));
        assertEquals(Color.GREEN,mid.getPixel(200,120));
        assertEquals(0,surface.commits);
        touch(view,MotionEvent.ACTION_UP,584,600);
        assertEquals(1,surface.commits);assertEquals(104,surface.x,.001f);assertEquals(128,surface.y,.001f);
        touch(view,MotionEvent.ACTION_DOWN,584,600);
        touch(view,MotionEvent.ACTION_MOVE,188,120);
        render(view,"03-overlap");
        touch(view,MotionEvent.ACTION_UP,188,120);
        assertEquals(Color.BLUE,render(view,"04-restored").getPixel(584,600));
        touch(view,MotionEvent.ACTION_DOWN,584,600);
        touch(view,MotionEvent.ACTION_MOVE,210,850);
        touch(view,MotionEvent.ACTION_CANCEL,210,850);
        assertEquals(Color.BLUE,render(view,"05-cancel").getPixel(584,600));
        assertEquals(1,surface.commits);
        assertEquals(2,surface.reads);
    }
    @Test public void letterboxZoomEdgesAndContinuousMoves(){
        PaperMotion p=new PaperMotion(plan());
        p.fit(1200,1188);
        assertEquals(180,p.left,.01f);
        assertEquals(-1,p.begin(70,20));
        p.zoomAt(780,120,780,120,2);
        assertEquals(0,p.begin(780,120));
        for(int i=0;i<=1200;i++){
            p.move(780,120+i*.5f);
            assertEquals(8+i/16f,p.y(0),.001f);
            assertEquals(108,p.x(0),.001f);
        }
        p.cancel();
        assertEquals(8,p.y(0),.001f);
        assertEquals(0,p.begin(780,120));
        p.move(-9000,9000);
        assertEquals(3,p.x(0),.001f);
        assertEquals(240.02f,p.y(0),.001f);
        assertTrue(p.finish());
    }
    private static float[] four(){
        return new float[]{210,297,3.2f,3,.4f,4,6,
            108,8,85.6f,53.98f,0,108,8,
            16.4f,8,85.6f,53.98f,1,16.4f,8,
            108,67.98f,85.6f,53.98f,2,108,67.98f,
            16.4f,67.98f,85.6f,53.98f,3,16.4f,67.98f};
    }
    @Test public void fourCardsFollowEverySampleAtPhoneSize()throws Exception{
        // The photographed screen has a 418 x 592 paper area, with horizontal gutters.
        var controller=org.robolectric.Robolectric.buildActivity(android.app.Activity.class).setup();
        try {
            Surface s=new Surface();s.detailed=true;s.expectedIndex=2;
            PaperView v=new PaperView(s);
            v.setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
            v.configure(four(),2);
            FrameLayout layout=new FrameLayout(s);
            controller.get().setContentView(layout);
            layout.addView(v,new FrameLayout.LayoutParams(562,592));
            layout.measure(View.MeasureSpec.makeMeasureSpec(562,View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(592,View.MeasureSpec.EXACTLY));
            layout.layout(0,0,562,592);
            assertTrue(v.isAttachedToWindow());
            float[] x=new float[8],y=new float[8];
            for(int i=0;i<8;i++){
                x[i]=v.getChildAt(i).getTranslationX();y[i]=v.getChildAt(i).getTranslationY();
            }
            render(v,"10-four-faces");
            touch(layout,MotionEvent.ACTION_DOWN,370,190);
            for(int i=1;i<=240;i++){
                int dx=-(i/4);
                touch(layout,MotionEvent.ACTION_MOVE,370+dx,190+i);
                for(int j=0;j<8;j++){
                    boolean moved=j==2||j==6;
                    assertEquals(x[j]+(moved?dx:0),v.getChildAt(j).getTranslationX(),.002f);
                    assertEquals(y[j]+(moved?i:0),v.getChildAt(j).getTranslationY(),.002f);
                }
                assertEquals(0,s.commits);
                if(i==120||i==240){
                    Bitmap frame=render(v,"11-before-up-"+i);
                    assertEquals(0xff1d6480,frame.getPixel(370+dx,190+i));
                    assertEquals(Color.WHITE,frame.getPixel(370,190));
                }
            }
            touch(layout,MotionEvent.ACTION_UP,310,430);
            assertEquals(1,s.commits);assertEquals(4,s.reads);
            assertEquals(108-60*297/592f,s.x,.002f);assertEquals(67.98f+240*297/592f,s.y,.002f);
            assertEquals(0xff1d6480,render(v,"12-after-up").getPixel(310,430));
            // Returning the slider to the saved spacing restores custom placements.
            v.spacing(13);
            assertEquals(y[6]+.5f*592/297,v.getChildAt(6).getTranslationY(),.002f);
            v.spacing(12);
            assertEquals(y[6]+240,v.getChildAt(6).getTranslationY(),.002f);
        } finally {controller.pause().stop().destroy();}
    }
    @Test public void noGuidesAndZoomStillTrackTheCorrectFace(){
        Surface s=new Surface();
        PaperView v=new PaperView(s);
        float[] p=four();p[5]=0;
        v.configure(p,2);attach(v,840,1188);
        assertEquals(4,v.getChildCount());
        v.toggleZoom();
        View face=v.getChildAt(0);
        assertEquals(2,face.getScaleX(),.001);
        float x=face.getTranslationX(),y=face.getTranslationY();
        touch(v,MotionEvent.ACTION_DOWN,x+67,y+80);
        touch(v,MotionEvent.ACTION_MOVE,x+125,y+88);
        assertEquals(x+58,face.getTranslationX(),.002);
        assertEquals(y+8,face.getTranslationY(),.002);
        touch(v,MotionEvent.ACTION_CANCEL,0,0);
        assertEquals(x,face.getTranslationX(),.002);
        assertEquals(y,face.getTranslationY(),.002);
        assertEquals(0,s.commits);
        v.toggleZoom();assertEquals(1,face.getScaleX(),.001);
    }
    @Test public void cropGuideBlackAndWhite()throws Exception{
        for(int color:new int[]{Color.WHITE,Color.BLACK}){
            Surface surface=new Surface();
            CropImage v=new CropImage(surface);
            Bitmap source=Bitmap.createBitmap(660,420,Bitmap.Config.ARGB_8888);
            source.eraseColor(color);
            v.configure(source,new float[]{.10f,.12f,.9f,.12f,.9f,.88f,.10f,.88f},
                0,"",false,true,true,false,-1);
            attach(v,702,462);
            Bitmap b=render(v,color==Color.WHITE?"06-light":"07-dark");
            boolean light=false,dark=false;
            for(int y=65;y<80;y++){
                int c=b.getPixel(200,y);
                if(Color.blue(c)>210 && Color.red(c)<130)light=true;
                if(Color.blue(c)<120 && Color.red(c)<70)dark=true;
            }
            assertTrue(light && dark);
            // Touching the line, away from the midpoint, must also open the loupe.
            touch(v,MotionEvent.ACTION_DOWN,200,71);
            Bitmap lens=render(v,color==Color.WHITE?"08-lens":"09-lens-dark");
            assertFalse(lens.sameAs(b));
            touch(v,MotionEvent.ACTION_CANCEL,200,71);
        }
    }
    @Test public void queuedControlsKeepOrderAndStopAtSave(){
        EditQueue queue=new EditQueue();
        queue.offer("slider:1","5");queue.offer("slider:1","70");
        queue.offer("slider:3","14");queue.offer("nudge:0","");queue.offer("nudge:0","");
        queue.offer("apply","");queue.offer("undo","");
        assertEquals("70",queue.poll().data());
        assertEquals("slider:3",queue.poll().tag());
        assertEquals("nudge:0",queue.poll().tag());
        assertEquals("nudge:0",queue.poll().tag());
        assertEquals("apply",queue.poll().tag());
        assertNull(queue.poll());
    }
    @Test public void watermarkAndEnglishAreReversible()throws Exception{
        Surface host=new Surface();
        PaperView view=new PaperView(host);
        view.configure(plan(),2);attach(view,840,1188);
        Bitmap plain=render(view,"20-plain");view.watermark("SAMPLE");
        Bitmap marked=render(view,"21-marked");
        assertFalse(plain.sameAs(marked));
        view.watermark("");
        assertTrue(plain.sameAs(render(view,"22-clear")));
        android.widget.TextView title=new android.widget.TextView(host);
        title.setText("البدائل");Words.en=true;
        try{Words.localize(title);assertEquals("Options",title.getText());}
        finally{Words.en=false;}
    }
}
