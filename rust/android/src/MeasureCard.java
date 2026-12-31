package iq.mustamsakati.paperstable;

import android.graphics.*;
import android.view.View;
import java.util.Locale;

/** A schematic at the edited aspect ratio. No personal photograph is loaded here. */
final class MeasureCard extends View {
    private final StudioSheet ui;
    private final Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF r=new RectF();
    private final float d;
    private float widthMm=85.6f,heightMm=53.98f;
    MeasureCard(StudioSheet panel){
        super(panel.host);ui=panel;d=getResources().getDisplayMetrics().density;
        setBackground(panel.shape(panel.s.fill,18,0));
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
    }
    void update(double width,double height){widthMm=(float)width;heightMm=(float)height;invalidate();}
    static String number(double value){
        String s=String.format(Locale.US,"%.2f",value);
        return s.endsWith(".00")?s.substring(0,s.length()-3):s;
    }
    private void box(Canvas c,float x,float y,float w,float h,float round,int color){
        ink.setStyle(Paint.Style.FILL);ink.setColor(color);r.set(x,y,x+w,y+h);c.drawRoundRect(r,round,round,ink);
    }
    private void measure(Canvas c,float len,float mm){
        ink.setColor(ui.s.primary);ink.setStrokeWidth(d);ink.setStyle(Paint.Style.STROKE);
        c.drawLine(0,0,len,0,ink);c.drawLine(0,-3*d,0,3*d,ink);c.drawLine(len,-3*d,len,3*d,ink);
        ink.setStyle(Paint.Style.FILL);ink.setTypeface(ui.s.bold);ink.setTextSize(12*d);ink.setTextAlign(Paint.Align.CENTER);
        String caption=number(mm)+" mm";float mid=len/2;
        c.drawText(caption,mid,-5*d,ink);
    }
    @Override protected void onDraw(Canvas c){
        super.onDraw(c);
        float w=getWidth(),h=getHeight();
        if(w<95*d||h<65*d)return;
        int key=ui.s.primary;
        ink.setColor(ui.tint(key,35));ink.setStyle(Paint.Style.FILL);
        for(float x=10*d;x<w;x+=12*d)for(float y=10*d;y<h;y+=12*d)c.drawCircle(x,y,.8f*d,ink);
        if(widthMm<=0||heightMm<=0)return;
        float scale=Math.min((w-78*d)/widthMm,(h-50*d)/heightMm);
        float a=widthMm*scale,b=heightMm*scale;
        float left=(w-a)/2+14*d,top=(h-b)/2+13*d;
        c.save();c.translate(left,top);float k=Math.min(a/1.586f,b),radius=Math.min(9*d,k*.105f);
        box(c,0,3*d,a,b,radius,ui.tint(key,35));
        box(c,0,0,a,b,radius,ui.s.surface);
        box(c,0,0,a,b,radius,ui.tint(key,24));
        ink.setColor(key);ink.setStyle(Paint.Style.STROKE);ink.setStrokeWidth(d*1.3f);c.drawRoundRect(r,radius,radius,ink);
        if(k>18*d){
            c.save();c.translate((a-1.586f*k)/2,(b-k)/2);c.scale(k,k);
            box(c,.11f,.15f,.42f,.059f,.025f,ui.tint(key,210));
            box(c,.11f,.35f,.7f,.045f,.025f,ui.tint(key,90));
            box(c,.11f,.49f,.56f,.045f,.025f,ui.tint(key,90));
            box(c,.11f,.63f,.65f,.045f,.025f,ui.tint(key,90));
            box(c,1f,.15f,.455f,.57f,.06f,ui.tint(key,40));
            ink.setColor(ui.tint(key,135));c.drawCircle(1.228f,.35f,.101f,ink);
            box(c,1.057f,.49f,.34f,.153f,.072f,ui.tint(key,135));
            for(int n=0;n<24;n++)box(c,.11f+n*.056f,.804f,n%3==0?.035f:.02f,.068f,0,ui.tint(key,130));
            c.restore();
        }
        c.save();c.translate(0,-10*d);measure(c,a,widthMm);c.restore();
        c.save();c.translate(-10*d,b);c.rotate(-90);measure(c,b,heightMm);c.restore();
        c.restore();
    }
}
