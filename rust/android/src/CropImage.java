package iq.mustamsakati.paperstable;

import android.content.Context;
import android.graphics.*;
import android.os.SystemClock;
import android.view.*;
import android.widget.ImageView;
import android.widget.TextView;
import java.util.Arrays;

/** Native drawing surface for Rust's normalized crop. The bitmap is immutable.
 * The lens and the page read the same unmodified texture, even at the edges. */
public final class CropImage extends ImageView {
    private native void moveHandle(float[] start,float[] result,int which,float dx,float dy,float aspect);
    private final CanvasEvents host;
    private final float d;
    private final int slop;
    private final Paint pen=new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint photo=new Paint(Paint.FILTER_BITMAP_FLAG);
    private final RectF image=new RectF(),thumb=new RectF();
    private final Path outline=new Path(),shade=new Path(),circle=new Path();
    private final float[] q=new float[8],start=new float[8];
    private final ScaleGestureDetector pinch;
    private static final int BLUE=0xff42e6ff,INK=0xff071c33;
    private Bitmap source,proof;
    private boolean region,marking;
    private final RectF box=new RectF(),paper=new RectF();
    private int weak=-1;
    private int active,grab=-1,pointer=-1;
    private float scale=1,panX,panY,x0,y0,initialX,initialY;
    private boolean panned,multi,inspect,rightLens;
    private long lastTap,lingerUntil;
    private float tapX,tapY;
    private final Runnable hideLens=()->{inspect=false;invalidate();};

    public CropImage(Context context) {
        super(context);
        host=(CanvasEvents)context;
        d=getResources().getDisplayMetrics().density;
        slop=ViewConfiguration.get(context).getScaledTouchSlop();
        thumb.set(-14*d,-6*d,14*d,6*d);
        pen.setStrokeJoin(Paint.Join.ROUND);
        pen.setStrokeCap(Paint.Cap.ROUND);
        pinch=new ScaleGestureDetector(context,new ScaleGestureDetector.SimpleOnScaleGestureListener(){
            private float fx,fy;
            @Override public boolean onScaleBegin(ScaleGestureDetector s){
                fx=s.getFocusX();fy=s.getFocusY();return true;
            }
            @Override public boolean onScale(ScaleGestureDetector s) {
                zoomAt(fx,fy,scale*s.getScaleFactor());
                panX+=s.getFocusX()-fx;panY+=s.getFocusY()-fy;
                fx=s.getFocusX();fy=s.getFocusY();fit();
                return true;
            }
        });
        pinch.setQuickScaleEnabled(false);
    }

    void configure(Bitmap b,float[] points,int selected,String label,boolean showLens,
                   boolean snapping,boolean undo,boolean redo,int weakSide){
        weak=weakSide;
        if(b!=source){
            source=b;
            setImageBitmap(b);
            scale=1;panX=panY=0;
            fit();
        }
        active=selected;
        System.arraycopy(points,0,q,0,8);
        TextView title=getRootView().findViewById(7700);
        if(title!=null){
            title.setText(Words.tr(label));
            updateTool();
            state(7701,undo);
            state(7702,redo);
            View snap=getRootView().findViewById(7703);
            if(snap!=null){
                snap.setSelected(snapping);
                snap.setAlpha(snapping?1f:.66f);
                if(snap.getBackground() instanceof android.graphics.drawable.GradientDrawable)
                    ((android.graphics.drawable.GradientDrawable)snap.getBackground()).setColor(snapping?0x448cbdff:0);
            }
        }
        long remaining=lingerUntil-SystemClock.uptimeMillis();
        inspect=showLens || remaining>0;
        removeCallbacks(hideLens);
        if(inspect){
            // Recenter a selected point which was outside the pinched viewport.
            if(hx(active)<12*d || hx(active)>getWidth()-12*d || hy(active)<12*d || hy(active)>getHeight()-12*d){
                panX+=getWidth()/2f-hx(active);
                panY+=getHeight()/2f-hy(active);
                fit();
            }
            rightLens=hx(active)<getWidth()/2f;
            postDelayed(hideLens,showLens?1050:remaining);
        }
        invalidate();
    }
    private void updateTool(){
        TextView tip=getRootView().findViewById(7704);
        if(tip!=null)tip.setText(region?Words.tr("ارسم مستطيلًا حول المستمسك المطلوب"):
            proof!=null?Words.tr("معاينة القص · المس الصورة للرجوع"):
            q[0]==0 && q[1]==0 && q[2]==1 && q[3]==0 && q[4]==1 && q[5]==1 && q[6]==0 && q[7]==1 ?
            Words.tr("الصورة كاملة · اسحب الزوايا إذا أردت تضييق الحواف."):
            weak<0?Words.tr("اسحب نقطة لإظهار العدسة، وقرّب بإصبعين."):Words.tr("راجع الضلع البرتقالي، فحدود الصورة غير واضحة هنا."));
        for(int id=7705;id<=7706;id++){
            View button=getRootView().findViewById(id);
            boolean selected=id==7705?region:proof!=null;
            if(button!=null && button.getBackground() instanceof android.graphics.drawable.GradientDrawable){
                android.graphics.drawable.GradientDrawable bg=(android.graphics.drawable.GradientDrawable)button.getBackground();
                bg.setStroke(selected?Math.round(2*d):0,0xff538ee8);
                button.setSelected(selected);
            }
        }
        invalidate();
    }
    boolean dismissTool(){
        if(!region && proof==null)return false;
        region=marking=false;proof=null;
        updateTool();
        return true;
    }
    void regionMode(){
        proof=null;region=!region;marking=false;inspect=false;
        updateTool();
    }
    void proof(Bitmap b){
        proof=b;region=marking=inspect=false;
        updateTool();
    }
    private boolean mark(MotionEvent e){
        float x=Math.min(image.right,Math.max(image.left,e.getX()));
        float y=Math.min(image.bottom,Math.max(image.top,e.getY()));
        int action=e.getActionMasked();
        if(action==MotionEvent.ACTION_DOWN){
            getParent().requestDisallowInterceptTouchEvent(true);
            x0=x;y0=y;marking=true;box.set(x,y,x,y);
        }else if(action==MotionEvent.ACTION_POINTER_DOWN || action==MotionEvent.ACTION_CANCEL){
            marking=false;
        }else if(marking){
            box.set(Math.min(x0,x),Math.min(y0,y),Math.max(x0,x),Math.max(y0,y));
            if(action==MotionEvent.ACTION_UP){
                marking=false;
                if(box.width()>12*d && box.height()>12*d){
                    region=false;
                    updateTool();
                    host.send("region",((box.left-image.left)/image.width())+","+((box.top-image.top)/image.height())+","
                            +((box.right-image.left)/image.width())+","+((box.bottom-image.top)/image.height()));
                }
            }
        }
        if(action==MotionEvent.ACTION_UP || action==MotionEvent.ACTION_CANCEL)
            getParent().requestDisallowInterceptTouchEvent(false);
        invalidate();return true;
    }
    private void state(int id,boolean enabled){
        View v=getRootView().findViewById(id);
        if(v!=null){
            v.setEnabled(enabled);
            v.setAlpha(enabled?1f:.36f);
        }
    }
    @Override protected void onDetachedFromWindow(){
        removeCallbacks(hideLens);super.onDetachedFromWindow();
    }
    @Override protected void onSizeChanged(int w,int h,int oldW,int oldH){
        super.onSizeChanged(w,h,oldW,oldH);
        fit();
    }
    private void fit(){
        if(source==null || getWidth()==0 || getHeight()==0)return;
        float vw=getWidth(),vh=getHeight();
        float pad=Math.min(21*d,Math.min(vw,vh)*.12f);
        float f=Math.min((vw-2*pad)/source.getWidth(),(vh-2*pad)/source.getHeight())*scale;
        float w=source.getWidth()*f,h=source.getHeight()*f;
        float maxX=Math.max(0,(w-vw)/2+pad),maxY=Math.max(0,(h-vh)/2+pad);
        panX=Math.max(-maxX,Math.min(panX,maxX));
        panY=Math.max(-maxY,Math.min(panY,maxY));
        image.set((vw-w)*.5f+panX,(vh-h)*.5f+panY,(vw+w)*.5f+panX,(vh+h)*.5f+panY);
    }
    private void zoomAt(float x,float y,float next){
        next=Math.max(1f,Math.min(6f,next));
        float ratio=next/scale;
        panX+=(x-image.centerX())*(1-ratio);
        panY+=(y-image.centerY())*(1-ratio);
        scale=next;
        fit();
        invalidate();
    }
    void toggleZoom(){
        if(scale>1.01f)zoomAt(0,0,1);
        else{
            zoomAt(hx(active),hy(active),2.4f);
            panX+=getWidth()/2f-hx(active);panY+=getHeight()/2f-hy(active);
            fit();
        }
    }
    private float pos(int i,int axis){
        int k=(i%4)*2+axis;
        return i<4?q[k]:(q[k]+q[(k+2)%8])*.5f;
    }
    private float hx(int i){return image.left+pos(i,0)*image.width();}
    private float hy(int i){return image.top+pos(i,1)*image.height();}
    private int hit(float x,float y){
        float limit=36*d;
        int best=-1;
        for(int i=0;i<8;i++){
            float dist=(float)Math.hypot(hx(i)-x,hy(i)-y);
            if(dist<limit){best=i;limit=dist;}
        }
        // The entire side is draggable, with priority for visible handles.
        if(best>=0)return best;
        limit=14*d;
        for(int i=0;i<4;i++){
            float u=hx(i),v=hy(i),a=hx((i+1)%4)-u,b=hy((i+1)%4)-v;
            float t=((x-u)*a+(y-v)*b)/Math.max(1,a*a+b*b);
            if(t<=0 || t>=1)continue;
            float dist=(float)Math.hypot(x-u-a*t,y-v-b*t);
            if(dist<limit){best=i+4;limit=dist;}
        }
        return best;
    }
    private void paint(int color,float width){
        pen.setColor(color);
        pen.setStrokeWidth(width*d);
        pen.setStyle(width==0?Paint.Style.FILL:Paint.Style.STROKE);
    }
    @Override protected void onDraw(Canvas c){
        if(source==null || image.isEmpty())return;
        if(proof!=null){
            float scale=Math.min((getWidth()-20*d)/proof.getWidth(),(getHeight()-20*d)/proof.getHeight());
            float x=getWidth()/2f,y=getHeight()/2f,w=scale*proof.getWidth()/2,h=scale*proof.getHeight()/2;
            paper.set(x-w,y-h,x+w,y+h);
            c.drawBitmap(proof,null,paper,photo);
            return;
        }
        c.drawBitmap(source,null,image,photo);
        if(region){
            if(marking){
                shade.rewind();shade.setFillType(Path.FillType.EVEN_ODD);
                shade.addRect(image,Path.Direction.CW);shade.addRect(box,Path.Direction.CW);
                paint(0x98000000,0);c.drawPath(shade,pen);
                paint(INK,4);c.drawRect(box,pen);paint(BLUE,2);c.drawRect(box,pen);
            }
            return;
        }
        outline.rewind();
        outline.moveTo(hx(0),hy(0));
        for(int i=1;i<4;i++)outline.lineTo(hx(i),hy(i));
        outline.close();
        shade.rewind();shade.setFillType(Path.FillType.EVEN_ODD);
        shade.addRect(image,Path.Direction.CW);
        shade.addPath(outline);
        paint(0x97000000,0);c.drawPath(shade,pen);
        if(grab!=-1){
            paint(0x9cffffff,.8f);
            for(int j=0;j<2;j++)for(int k=1;k<3;k++){
                int a=j,b=j+1,r=(j+3)%4,s=(j+2)%4;
                float t=k/3f;
                c.drawLine(hx(a)+(hx(b)-hx(a))*t,hy(a)+(hy(b)-hy(a))*t,
                        hx(r)+(hx(s)-hx(r))*t,hy(r)+(hy(s)-hy(r))*t,pen);
            }
        }
        // One light stroke on a dark keyline stays legible over white
        // paper, a dark table and coloured photo backgrounds.
        paint(INK,4.6f);c.drawPath(outline,pen);
        paint(BLUE,2.25f);c.drawPath(outline,pen);
        if(weak>=0 && grab<0){
            int j=(weak+1)%4;
            paint(0xffffad36,2.5f);
            c.drawLine(hx(weak),hy(weak),hx(j),hy(j),pen);
        }
        for(int i=7;i>=0;i--){
            float x=hx(i),y=hy(i);
            boolean selected=i==active;
            int color=selected?0xffffc54e:BLUE;
            if(i<4){
                float radius=(selected?10:8)*d;
                // Leave the centre open to show exactly where lines meet.
                paint(INK,6);c.drawCircle(x,y,radius,pen);
                paint(color,3.3f);c.drawCircle(x,y,radius,pen);
                paint(INK,0);c.drawCircle(x,y,2.6f*d,pen);
                paint(Color.WHITE,0);c.drawCircle(x,y,1.45f*d,pen);
            } else {
                int a=i-4,b=(a+1)%4;
                c.save();c.translate(x,y);
                c.rotate((float)Math.toDegrees(Math.atan2(hy(b)-hy(a),hx(b)-hx(a))));
                paint(INK,0);c.drawRoundRect(thumb,6*d,6*d,pen);
                paint(color,2);c.drawRoundRect(thumb,6*d,6*d,pen);
                paint(Color.WHITE,1.65f);c.drawLine(-7*d,0,7*d,0,pen);
                c.restore();
            }
        }
        if(grab!=-1 || inspect)lens(c,hx(active),hy(active));
    }
    private void lens(Canvas c,float x,float y){
        float radius=Math.min(89*d,Math.min(getWidth(),getHeight())*.236f);
        float gap=10*d;
        // Hysteresis keeps the loupe from switching sides at the midline.
        if(x<getWidth()*.41f)rightLens=true;
        if(x>getWidth()*.59f)rightLens=false;
        float cx=rightLens?getWidth()-gap-radius:gap+radius,cy=gap+radius;
        if(Math.hypot(cx-x,cy-y)<radius+38*d)cy=getHeight()-gap-radius;
        paint(0x50000000,0);c.drawCircle(cx,cy+3*d,radius+3*d,pen);
        circle.rewind();
        circle.addCircle(cx,cy,radius,Path.Direction.CW);
        c.save();c.clipPath(circle);c.drawColor(INK);
        c.translate(cx,cy);c.scale(4f,4f);c.translate(-x,-y);
        c.drawBitmap(source,null,image,photo);
        c.restore();
        // Extrapolate the two meeting edges, leaving the centre clear.
        c.save();c.clipPath(circle);
        int a=active%4;
        ray(c,cx,cy,x,y,active<4?(a+3)%4:a,radius);
        ray(c,cx,cy,x,y,(a+1)%4,radius);
        c.restore();
        paint(Color.WHITE,4);c.drawCircle(cx,cy,radius,pen);
        paint(0xff2864c6,2);c.drawCircle(cx,cy,radius,pen);
        for(int i=0;i<2;i++){
            paint(i==0?0xbb000000:Color.WHITE,i==0?3.4f:1.6f);
            for(int k=-1;k<=1;k+=2){
                c.drawLine(cx+k*4*d,cy,cx+k*18*d,cy,pen);
                c.drawLine(cx,cy+k*4*d,cx,cy+k*18*d,pen);
            }
        }
    }
    private void ray(Canvas c,float cx,float cy,float x,float y,int corner,float radius){
        float dx=hx(corner)-x,dy=hy(corner)-y;
        float len=(float)Math.hypot(dx,dy);
        if(len<1)return;
        dx/=len;dy/=len;
        for(int pass=0;pass<2;pass++){
            paint(pass==0?0xb0122237:BLUE,pass==0?3f:1.25f);
            for(float t=22*d;t<radius;t+=11*d)
                c.drawLine(cx+t*dx,cy+t*dy,cx+(t+6*d)*dx,cy+(t+6*d)*dy,pen);
        }
    }
    // Update geometry inside the input callback. Android coalesces invalidations
    // for the next display vsync, without a second frame callback in between.
    private void drag(float dx,float dy){
        if(!panned && Math.hypot(dx,dy)<slop*.42f)return;
        panned=true;
        if(grab>=0){
            moveHandle(start,q,grab,dx/image.width(),dy/image.height(),image.width()/image.height());
        }else{
            panX=initialX+dx;panY=initialY+dy;
            fit();
        }
        invalidate();
    }
    @Override public boolean onTouchEvent(MotionEvent e){
        if(source==null || image.isEmpty())return false;
        int action=e.getActionMasked();
        if(action==MotionEvent.ACTION_DOWN && !host.ready())return false;
        if(proof!=null){
            if(action==MotionEvent.ACTION_UP)dismissTool();
            return true;
        }
        if(region)return mark(e);
        pinch.onTouchEvent(e);
        if(action==MotionEvent.ACTION_DOWN){
            getParent().requestDisallowInterceptTouchEvent(true);
            x0=e.getX();y0=e.getY();
            initialX=panX;initialY=panY;
            inspect=false;lingerUntil=0;panned=false;multi=false;
            pointer=e.getPointerId(0);
            grab=hit(x0,y0);
            if(grab>=0){
                removeCallbacks(hideLens);
                System.arraycopy(q,0,start,0,8);
                active=grab;rightLens=x0<getWidth()/2f;
                performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK);
            }
            invalidate();
        }else if(action==MotionEvent.ACTION_POINTER_DOWN || action==MotionEvent.ACTION_CANCEL){
            if(grab>=0)System.arraycopy(start,0,q,0,8);
            multi=true;grab=-1;lastTap=0;
            invalidate();
        }else if(!multi && e.getPointerId(0)==pointer && (action==MotionEvent.ACTION_MOVE || action==MotionEvent.ACTION_UP)){
            drag(e.getX()-x0,e.getY()-y0);
            if(action==MotionEvent.ACTION_UP){
                if(grab>=0){
                    if(panned){
                        inspect=true;lingerUntil=SystemClock.uptimeMillis()+520;
                        removeCallbacks(hideLens);postDelayed(hideLens,520);
                    }
                    StringBuilder data=new StringBuilder();
                    if(!Arrays.equals(start,q))for(float v:q){if(data.length()>0)data.append(',');data.append(v);}
                    host.send("crop_commit:"+active,data.toString());
                }else if(!panned){
                    long now=SystemClock.uptimeMillis();
                    if(now-lastTap<ViewConfiguration.getDoubleTapTimeout() && Math.hypot(x0-tapX,y0-tapY)<32*d){
                        zoomAt(x0,y0,scale>1?1:2.4f);lastTap=0;
                    }else{tapX=x0;tapY=y0;lastTap=now;}
                }
            }
        }
        if(action==MotionEvent.ACTION_UP || action==MotionEvent.ACTION_CANCEL){
            grab=-1;pointer=-1;
            getParent().requestDisallowInterceptTouchEvent(false);
            invalidate();
        }
        return true;
    }
}
