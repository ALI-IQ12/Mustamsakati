package iq.mustamsakati.paperstable;

import static org.junit.Assert.*;
import android.app.Activity;
import android.graphics.*;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.util.function.Consumer;
import org.json.*;
import org.junit.*;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.GraphicsMode;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=34,qualifiers="w390dp-h820dp-mdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
public class PanelTest implements StudioSheet.Events {
    private static final int[] LIGHT={0xffeef3fb,0xffffffff,0xff101e42,0xff5a6a7c,0xffe6eeff,0xffb12334,0xfff4f7fa,0xffe1e8ed,0xff2048a6,0xff2048a6};
    private static final int[] NIGHT={0xff000000,0xff121315,0xfff8f9fc,0xffbac2d0,0xff20242b,0xffffaaa8,0xff1a1b1e,0xff26272b,0xfff5cb83,0xff856220};
    private static final String SIZE="{\"type\":\"size\",\"size\":[85.60,53.98]}";
    private static final String STRENGTH="{\"type\":\"strength\",\"values\":[32,61,45,25,54,70],\"haze\":37}";
    private static final String PAPER="{\"type\":\"paper\",\"current\":{\"edge\":false,\"pack\":true,\"landscape\":true},\"templates\":{\"A4\":{\"paper\":0,\"gap\":12}}}";
    private StudioSheet.Owner owner;
    private String tag,value;
    private int sends;
    private Consumer<Bitmap> finishSample;
    private int[] params;
    public void send(String action,String data){sends++;tag=action;value=data;}
    public void checked(String action){send(action,"checked");}
    public Bitmap image(String key){
        Bitmap b=Bitmap.createBitmap(448,280,Bitmap.Config.ARGB_8888);
        Canvas c=new Canvas(b);c.drawColor(key.equals("sample")?0xfff9f8f5:0xffc1b397);
        Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setColor(0xff133470);p.setTextSize(26);
        c.drawText("01    /    SAMPLE",34,48,p);
        p.setColor(0xffc99039);c.drawCircle(386,40,18,p);
        p.setColor(0xff354862);
        for(int i=0;i<5;i++)c.drawRoundRect(35,90+i*32,i==4?245:406-28*(i%3),97+i*32,4,4,p);
        return b;
    }
    public void adjustPreview(int[] input,Consumer<Bitmap> done){params=input;finishSample=done;}
    @Before public void setup(){
        Words.en=false;
        owner=new StudioSheet.Owner(Robolectric.buildActivity(Activity.class).setup().get());
        owner.set(LIGHT,0);
    }
    @After public void close(){Words.en=false;owner.close();}
    private StudioSheet top(){return owner.stack.get(owner.stack.size()-1);}
    private StudioSheet open(String raw)throws Exception{
        new Controls(owner,this).open(raw);return top();
    }
    private View find(String key){View v=top().panel.findViewWithTag(key);assertNotNull(key,v);return v;}
    private void click(String key){assertTrue(find(key).performClick());}
    private void render(String file,int w,int h)throws Exception{
        StudioSheet p=top();View root=p.shade;
        assertTrue(p.dialog.isShowing());
        assertTrue((p.dialog.getWindow().getAttributes().flags&WindowManager.LayoutParams.FLAG_SECURE)!=0);
        int exact=View.MeasureSpec.EXACTLY;
        root.measure(View.MeasureSpec.makeMeasureSpec(w,exact),View.MeasureSpec.makeMeasureSpec(h,exact));
        root.layout(0,0,w,h);
        root.getViewTreeObserver().dispatchOnPreDraw();
        assertTrue(p.panel.getTop()>=0);assertTrue(p.panel.getBottom()<=h);
        assertTrue(p.panel.getWidth()<=p.dp(560));
        if(root.findViewWithTag("apply")!=null){
            Rect button=new Rect();find("apply").getDrawingRect(button);
            p.shade.offsetDescendantRectToMyCoords(find("apply"),button);
            assertTrue(button.toString(),button.height()>=p.dp(44)&&button.bottom<=h);
            assertTrue(p.scroll.getHeight()>0);
        }
        Bitmap b=Bitmap.createBitmap(w,h,Bitmap.Config.ARGB_8888);
        b.eraseColor(p.s.dark?0xff000000:0xff898e99);
        root.draw(new Canvas(b));
        if(file.startsWith("card-")){
            for(String tag:new String[]{"width","height"}){
                Rect box=new Rect();find(tag).getDrawingRect(box);
                p.shade.offsetDescendantRectToMyCoords(find(tag),box);
                box.inset(p.dp(10),p.dp(6));
                int strokes=0;
                for(int y=box.top;y<box.bottom;y++)for(int x=box.left;x<box.right;x++)
                    if(Math.abs(Color.green(b.getPixel(x,y))-Color.green(p.s.fill))>120)strokes++;
                assertTrue(tag+" missing digits in "+file+" at "+box+", pixels "+strokes,strokes>45);
            }
        }
        if(System.getenv("RUNNER_TEMP")!=null){
            File dir=new File(System.getenv("RUNNER_TEMP"),"canvas-checks");dir.mkdirs();
            try(FileOutputStream stream=new FileOutputStream(new File(dir,file+".png"))){
                assertTrue(b.compress(Bitmap.CompressFormat.PNG,100,stream));
            }
        }
    }
    @Test public void cardAcceptsArabicAndValidatesWithoutClosing()throws Exception{
        StudioSheet p=open(SIZE);render("card-light",390,630);
        EditText w=(EditText)find("width"),h=(EditText)find("height");
        Rect wBox=new Rect(),hBox=new Rect();
        w.getDrawingRect(wBox);p.shade.offsetDescendantRectToMyCoords(w,wBox);
        h.getDrawingRect(hBox);p.shade.offsetDescendantRectToMyCoords(h,hBox);
        assertTrue(wBox.left>hBox.right);
        w.setText("999");click("apply");
        assertTrue(p.dialog.isShowing());assertEquals(View.VISIBLE,p.error.getVisibility());assertEquals(0,sends);
        assertTrue(w.hasFocus());assertEquals("999",w.getText().toString());
        render("card-small-keyboard",320,308);
        w.setText("٨٥٫٦");render("card-focused",390,600);
        h.setText("۵۳,۹۸");
        assertEquals(View.GONE,p.error.getVisibility());click("apply");
        assertEquals("size",tag);assertEquals("[85.6,53.98]",value);assertEquals(1,sends);
        assertFalse(p.dialog.isShowing());
    }
    @Test public void standardAndSwapOnlyChangeTheDraft()throws Exception{
        owner.set(NIGHT,0);open(SIZE);render("card-night",390,630);
        click("swap");assertEquals(53.98,Controls.number((EditText)find("width")),0.001);
        click("standard");assertEquals(85.6,Controls.number((EditText)find("width")),0.001);
        click("cancel");assertEquals(0,sends);assertFalse(owner.active());
    }
    @Test public void slidersKeepOrderingAndIgnoreLatePreviewAfterClose()throws Exception{
        owner.set(NIGHT,0);StudioSheet p=open(STRENGTH);
        assertArrayEquals(new int[]{61,32,37,25,54,45,70},params);
        finishSample.accept(image("sample"));render("enhance-night",390,820);
        click("compare");assertEquals("بعد",((TextView)find("compare")).getText().toString());click("compare");
        ((SeekBar)find("bar2")).setProgress(86);click("reset");
        assertEquals(37,((SeekBar)find("bar2")).getProgress());
        ((SeekBar)find("bar6")).setProgress(99);click("apply");
        finishSample.accept(image("sample"));assertFalse(p.dialog.isShowing());
        assertEquals("set_strength",tag);assertEquals("[61, 32, 37, 25, 54, 45, 99]",value);assertEquals(1,sends);
    }
    @Test public void scrollingAndLanguageFollowApp()throws Exception{
        open(STRENGTH);finishSample.accept(image("sample"));render("enhance-light",390,820);
        render("enhance-small",320,490);assertTrue(top().body.getHeight()>top().scroll.getHeight());
        assertTrue(top().scroll.getHeight()>=top().dp(165));
        click("cancel");Words.en=true;owner.set(LIGHT,2);
        StudioSheet p=open(SIZE);render("card-english",740,680);
        assertEquals("Card size",p.panel.getAccessibilityPaneTitle());
        assertEquals(View.LAYOUT_DIRECTION_LTR,p.shade.getLayoutDirection());
        click("cancel");assertEquals(0,sends);
    }
    @Test public void overwriteAsksFirstAndKeepsNewFlags()throws Exception{
        StudioSheet p=open(PAPER);render("print-templates",390,750);
        ((Switch)p.body.getChildAt(0)).performClick();
        ((EditText)find("profile")).setText("A4");click("store");
        assertNotSame(p,top());assertEquals(0,sends);click("cancel");
        assertTrue(p.dialog.isShowing());p.panel.findViewWithTag("store").performClick();click("apply");
        assertEquals("profile_store",tag);assertEquals("[\"A4\",[true,true,true]]",value);assertEquals(1,sends);
    }
    @Test public void lockedExportRequiresValidInputsAndWipesField()throws Exception{
        new Controls(owner,this).protect("",s->fail(),(name,secret,mode)->{
            assertEquals(0,mode);assertEquals(8,secret.length);sends++;
        });
        StudioSheet p=top();render("secure-copy",390,760);click("apply");assertTrue(p.dialog.isShowing());
        EditText secret=(EditText)find("secret");assertFalse(secret.isSaveEnabled());
        secret.setText("123");click("apply");assertEquals(0,sends);
        secret.setText("12345678");click("apply");assertEquals(0,secret.length());assertEquals(1,sends);
    }
    @Test public void rulerRenameAndReplacementValidateBeforeLeaving()throws Exception{
        new Controls(owner,this).ruler();
        render("calibration",390,560);
        EditText length=(EditText)find("length");length.setText("94");click("apply");
        assertTrue(owner.active());assertEquals(0,sends);
        length.setText("٩٨٫٥");click("apply");assertEquals("ruler_apply",tag);assertEquals("98.5",value);
        new Controls(owner,this).rename("9");click("apply");
        assertTrue(owner.active());assertEquals(1,sends);
        ((EditText)find("filename")).setText("  المصارف  ");click("apply");
        assertEquals("pdf_title:9",tag);assertEquals("المصارف",value);
        new Controls(owner,this).replace("2");render("replacement",390,440);
        top().body.getChildAt(1).performClick();
        assertEquals("replace_image:2",tag);assertEquals("gallery",value);
    }
    @Test public void reviewScanAndCropKeepCallbacks()throws Exception{
        open("{\"type\":\"check\",\"issues\":[\"راجع الوضوح\"],\"action\":\"print\"}");
        click("cancel");assertEquals(0,sends);
        new Controls(owner,this).open("{\"type\":\"check\",\"issues\":[],\"action\":\"print\"}");
        assertEquals("print",tag);assertEquals("checked",value);
        open("{\"type\":\"scan\",\"prefs\":{\"manual_edges\":false,\"original\":true,\"steady\":true,\"burst\":false}}");
        render("scan-options",390,640);click("apply");assertEquals("[true,false,true,false,false]",value);
        open("{\"type\":\"small\"}");click("apply");assertEquals("confirmed_crop",tag);
        open("{\"type\":\"redraw\"}");click("apply");assertEquals("redraw_crop",tag);
        String q="[[0,0],[1,0],[1,1],[0,1]]";
        StudioSheet crop=open("{\"type\":\"crop\",\"items\":[{\"label\":\"Rust\",\"quad\":"+q+"}]}");
        render("crop-option",390,480);
        ((LinearLayout)crop.body.getChildAt(0)).getChildAt(0).performClick();
        assertEquals("candidate",tag);assertEquals(q,value);
    }
}
