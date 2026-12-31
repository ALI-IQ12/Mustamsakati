package iq.mustamsakati.paperstable;

import android.content.Context;
import android.graphics.*;
import android.view.*;
import android.widget.Toast;

/** A movable Android render node per face. Only the final mm position goes to Rust. */
public final class PaperView extends ViewGroup {
    private final CanvasEvents host;
    private String watermark="";
    void watermark(String value){
        watermark=value;
        for(Layer v:faces)v.invalidate();
    }
    private PaperMotion page;
    private int sheet,pointer=-1;
    private Layer[] faces,guides;
    private final Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG);
    private final float dp;
    private final ScaleGestureDetector pinch;
    private float downX,downY,left,top,focusX,focusY;
    private boolean multi,moving;
    private long previousTap;
    private float tapX,tapY;

    public PaperView(Context context){
        super(context);
        host=(CanvasEvents)context;
        dp=getResources().getDisplayMetrics().density;
        setWillNotDraw(false);
        setChildrenDrawingOrderEnabled(true);
        setMotionEventSplittingEnabled(false);
        pinch=new ScaleGestureDetector(context,new ScaleGestureDetector.SimpleOnScaleGestureListener(){
            @Override public boolean onScaleBegin(ScaleGestureDetector d){
                focusX=d.getFocusX();focusY=d.getFocusY();return true;
            }
            @Override public boolean onScale(ScaleGestureDetector d){
                page.zoomAt(focusX,focusY,d.getFocusX(),d.getFocusY(),d.getScaleFactor());
                focusX=d.getFocusX();focusY=d.getFocusY();sync(true);return true;
            }
        });
        pinch.setQuickScaleEnabled(false);
    }

    void configure(float[] plan,int sheet){
        this.sheet=sheet;
        page=new PaperMotion(plan);
        faces=new Layer[page.count];
        guides=new Layer[page.count];
        // As in the PDF, all cut lines sit below all photos.
        if(page.guideEnd>0)for(int i=0;i<page.count;i++){
            guides[i]=new Layer(i,null);
            addView(guides[i],new LayoutParams(1,1));
        }
        for(int i=0;i<page.count;i++){
            int source=page.source(i);
            Paint p;
            if(source<i)p=faces[source].art;
            else{
                Bitmap b=host.image("face-"+source);
                if(b==null)throw new IllegalStateException("Missing card preview");
                p=new Paint(Paint.FILTER_BITMAP_FLAG|Paint.ANTI_ALIAS_FLAG);
                BitmapShader shader=new BitmapShader(b,Shader.TileMode.CLAMP,Shader.TileMode.CLAMP);
                Matrix m=new Matrix();
                m.setScale(page.w(i)/b.getWidth(),page.h(i)/b.getHeight());
                shader.setLocalMatrix(m);
                p.setShader(shader);
            }
            faces[i]=new Layer(i,p);
            addView(faces[i],new LayoutParams(1,1));
        }
    }
    @Override protected void onMeasure(int widthSpec,int heightSpec){
        int w=MeasureSpec.getSize(widthSpec),h=MeasureSpec.getSize(heightSpec);
        setMeasuredDimension(w,h);
        float base=Math.min(w/page.width,h/page.height);
        for(int i=0;i<getChildCount();i++){
            Layer child=(Layer)getChildAt(i);
            float pad=child.pad(base);
            child.measure(MeasureSpec.makeMeasureSpec((int)Math.ceil(page.w(child.index)*base+2*pad),MeasureSpec.EXACTLY),
                          MeasureSpec.makeMeasureSpec((int)Math.ceil(page.h(child.index)*base+2*pad),MeasureSpec.EXACTLY));
        }
    }
    @Override protected void onLayout(boolean changed,int l,int t,int r,int b){
        if(changed || page.base<=0){
            page.cancel();page.fit(r-l,b-t);
        }
        for(int i=0;i<getChildCount();i++){
            View child=getChildAt(i);
            child.layout(0,0,child.getMeasuredWidth(),child.getMeasuredHeight());
        }
        sync(true);
    }
    @Override protected void onDetachedFromWindow(){
        page.cancel();pointer=-1;super.onDetachedFromWindow();
    }
    private void position(int i){
        faces[i].position();
        if(guides[i]!=null)guides[i].position();
    }
    private void sync(boolean resized){
        for(int i=0;i<page.count;i++){
            position(i);
            if(resized){
                faces[i].invalidate();
                if(guides[i]!=null)guides[i].invalidate();
            }
        }
        invalidate();
    }
    void radius(int tenthMm){
        page.radius=tenthMm/10f;
        for(Layer v:faces)v.invalidate();
    }
    void spacing(int halves){
        if(page.spacing(halves))sync(false);
    }
    void toggleZoom(){
        if(page.active>=0 || page.scale<=0)return;
        float x=getWidth()/2f,y=getHeight()/2f;
        // Centre first on the occupied rows, not the empty bottom of A4.
        float top=page.height,bottom=0;
        for(int i=0;i<page.count;i++){
            top=Math.min(top,page.y(i));bottom=Math.max(bottom,page.y(i)+page.h(i));
        }
        page.zoomAt(x,page.top+(top+bottom)*.5f*page.scale,x,y,page.zoom>1.01f?1/page.zoom:2);
        sync(true);
    }
    @Override protected int getChildDrawingOrder(int count,int index){
        if(page.active<0)return index;
        int selected=count-page.count+page.active;
        if(index==count-1)return selected;
        return index>=selected?index+1:index;
    }
    @Override protected void onDraw(Canvas c){
        ink.setStyle(Paint.Style.FILL);ink.setColor(Color.WHITE);
        c.drawRect(page.left,page.top,page.left+page.width*page.scale,page.top+page.height*page.scale,ink);
    }
    @Override protected void dispatchDraw(Canvas c){
        c.save();
        c.clipRect(page.left,page.top,page.left+page.width*page.scale,page.top+page.height*page.scale);
        super.dispatchDraw(c);
        c.restore();
    }

    private final class Layer extends View {
        final int index;
        final Paint art;
        Layer(int index,Paint art){
            super(PaperView.this.getContext());
            this.index=index;this.art=art;
            setPivotX(0);setPivotY(0);
            setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
        }
        float pad(float base){return art==null?page.guideEnd*base+dp:4*dp;}
        void position(){
            float edge=pad(page.base)*page.zoom;
            setScaleX(page.zoom);setScaleY(page.zoom);
            setTranslationX(page.left+page.x(index)*page.scale-edge);
            setTranslationY(page.top+page.y(index)*page.scale-edge);
        }
        @Override protected void onDraw(Canvas c){
            if(page.scale<=0)return;
            float pad=pad(page.base);
            c.save();c.translate(pad,pad);c.scale(page.base,page.base);
            float w=page.w(index),h=page.h(index);
            if(art==null){
                stroke(0xff151515,1.18f);
                for(int sx=-1;sx<=1;sx+=2)for(int sy=-1;sy<=1;sy+=2){
                    float x=sx>0?w:0,y=sy>0?h:0;
                    c.drawLine(x+sx*page.guideStart,y,x+sx*page.guideEnd,y,ink);
                    c.drawLine(x,y+sy*page.guideStart,x,y+sy*page.guideEnd,ink);
                }
            }else{
                float r=page.radius;
                boolean selected=page.active==index;
                boolean warning=page.collision>=0 && (selected||page.collision==index);
                if(selected){
                    ink.setStyle(Paint.Style.FILL);ink.setColor(0x33000000);
                    float shadow=2*dp/page.scale;
                    c.drawRoundRect(0,shadow,w,h+shadow,r,r,ink);
                }
                c.drawRoundRect(0,0,w,h,r,r,art);
                if(!watermark.isEmpty())iq.mustamsakati.rebuild.PdfOptions.draw(c,w,h,watermark,0x40000000);
                if(selected || warning){
                    stroke(Color.WHITE,3.6f);c.drawRoundRect(0,0,w,h,r,r,ink);
                    stroke(warning?0xffd23518:0xff195cd8,2f);c.drawRoundRect(0,0,w,h,r,r,ink);
                }
            }
            c.restore();
        }
    }
    private void stroke(int color,float thickness){
        ink.setStyle(Paint.Style.STROKE);
        ink.setStrokeWidth(thickness*dp/page.scale);
        ink.setColor(color);
    }
    private void endDrag(boolean commit){
        int which=page.active,other=page.collision;
        if(which<0)return;
        if(!commit)page.cancel();
        else if(page.finish())host.place(this,sheet,which,page.x(which),page.y(which));
        else if(other>=0){
            performHapticFeedback(HapticFeedbackConstants.REJECT);
            Toast.makeText(getContext(),Words.tr("تداخلت البطاقتان، أعدنا البطاقة إلى موضعها."),Toast.LENGTH_SHORT).show();
        }
        position(which);
        faces[which].invalidate();
        if(other>=0)faces[other].invalidate();
        invalidate();
    }
    private void follow(float x,float y){
        int other=page.collision;
        page.move(x,y);
        // Ordinary samples update the two transforms only. No layout,
        // bitmap work, JNI, or frame-delay animation between touch and draw.
        position(page.active);
        if(page.collision!=other){
            faces[page.active].invalidate();
            if(other>=0)faces[other].invalidate();
            if(page.collision>=0)faces[page.collision].invalidate();
        }
    }
    @Override public boolean onInterceptTouchEvent(MotionEvent e){return true;}
    @Override public boolean onTouchEvent(MotionEvent e){
        int action=e.getActionMasked();
        if(action==MotionEvent.ACTION_DOWN && !host.ready())return false;
        pinch.onTouchEvent(e);
        if(action==MotionEvent.ACTION_DOWN){
            getParent().requestDisallowInterceptTouchEvent(true);
            downX=e.getX();downY=e.getY();pointer=e.getPointerId(0);
            multi=moving=false;left=page.left;top=page.top;
            int which=page.begin(downX,downY);
            if(which>=0){
                if(isAttachedToWindow())requestUnbufferedDispatch(e);
                faces[which].invalidate();
                invalidate();
            }
            return true;
        }
        if(action==MotionEvent.ACTION_CANCEL || action==MotionEvent.ACTION_POINTER_DOWN){
            endDrag(false);multi=true;previousTap=0;
        }
        int index=e.findPointerIndex(pointer);
        if(!multi && index>=0 && (action==MotionEvent.ACTION_MOVE || action==MotionEvent.ACTION_UP)){
            float x=e.getX(index),y=e.getY(index);
            float dx=x-downX,dy=y-downY;
            if(dx!=0 || dy!=0)moving=true;
            if(moving){
                previousTap=0;
                if(page.active>=0)follow(x,y);
                else if(page.zoom>1){page.pan(left+dx,top+dy);sync(false);}
            }
            if(action==MotionEvent.ACTION_UP){
                endDrag(true);
                if(!moving){
                    long now=e.getEventTime();
                    if(previousTap>0 && now-previousTap<ViewConfiguration.getDoubleTapTimeout()
                            && Math.hypot(x-tapX,y-tapY)<32*dp){
                        page.zoomAt(x,y,x,y,page.zoom>1.01f?1/page.zoom:2f);
                        previousTap=0;sync(true);
                    }else{tapX=x;tapY=y;previousTap=now;}
                }
            }
        }
        if(action==MotionEvent.ACTION_UP || action==MotionEvent.ACTION_CANCEL){
            pointer=-1;getParent().requestDisallowInterceptTouchEvent(false);
        }
        return true;
    }
}
