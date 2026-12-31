package iq.mustamsakati.paperstable;
import android.content.Context;
import android.graphics.*;
import android.view.MotionEvent;
import android.widget.ImageView;

// Paint two Rust-rendered frames using the same fit matrix. No file access on touch.
public final class CompareImage extends ImageView {
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG|Paint.FILTER_BITMAP_FLAG);
    private final RectF bounds = new RectF();
    private Bitmap before;
    private float ratio = .50f;
    private boolean detail;
    private float startX,startY,zoom=2.1f,dx,dy;
    private final android.view.ScaleGestureDetector pinch;
    private final Matrix matrix=new Matrix();
    private final float dp;
    public CompareImage(Context context) {
        super(context);
        dp = context.getResources().getDisplayMetrics().density;
        setClickable(true);
        pinch=new android.view.ScaleGestureDetector(context,new android.view.ScaleGestureDetector.SimpleOnScaleGestureListener(){
            public boolean onScale(android.view.ScaleGestureDetector detector){
                zoom=Math.max(1f,Math.min(5f,zoom*detector.getScaleFactor()));
                invalidate();
                return true;
            }
        });
    }
    public void magnify(){
        detail=true;
        setScaleType(ScaleType.MATRIX);
        invalidate();
    }
    public void configure(Bitmap source) {
        before=source;
        invalidate();
    }
    @Override protected void onDraw(Canvas canvas) {
        if(detail && getDrawable()!=null){
            float w=getDrawable().getIntrinsicWidth(),h=getDrawable().getIntrinsicHeight();
            float scale=Math.min(getWidth()/w,getHeight()/h)*zoom;
            float u=Math.max(0,(w*scale-getWidth())/2),v=Math.max(0,(h*scale-getHeight())/2);
            dx=Math.max(-u,Math.min(u,dx));
            dy=Math.max(-v,Math.min(v,dy));
            matrix.setScale(scale,scale);
            matrix.postTranslate((getWidth()-w*scale)/2+dx,(getHeight()-h*scale)/2+dy);
            setImageMatrix(matrix);
        }
        super.onDraw(canvas);
        if(before==null || getDrawable()==null) return;
        bounds.set(getDrawable().getBounds());
        getImageMatrix().mapRect(bounds);
        if(bounds.width()<=0) return;
        float x=bounds.left+ratio*bounds.width(), y=bounds.centerY();
        int save=canvas.save();
        canvas.clipRect(bounds.left,bounds.top,x,bounds.bottom);
        canvas.drawBitmap(before,null,bounds,paint);
        canvas.restoreToCount(save);
        paint.setStrokeWidth(2*dp);
        paint.setColor(0x44344556);
        canvas.drawCircle(x,y+dp,16*dp,paint);
        paint.setColor(Color.WHITE);
        canvas.drawLine(x,bounds.top,x,bounds.bottom,paint);
        canvas.drawCircle(x,y,15.5f*dp,paint);
        paint.setColor(0xff152437);
        paint.setStrokeWidth(1.55f*dp);
        canvas.drawLine(x-6*dp,y,x+6*dp,y,paint);
        for(int i=-1;i<=1;i+=2) {
            canvas.drawLine(x+i*6*dp,y,x+i*3*dp,y-3*dp,paint);
            canvas.drawLine(x+i*6*dp,y,x+i*3*dp,y+3*dp,paint);
        }
    }
    @Override public boolean performClick() {
        super.performClick();
        ratio=ratio<.5f ? 1f : 0f;
        invalidate();
        return true;
    }
    @Override public boolean onTouchEvent(MotionEvent e) {
        if(detail) {
            pinch.onTouchEvent(e);
            if(e.getPointerCount()==1 && e.getActionMasked()==MotionEvent.ACTION_MOVE && !pinch.isInProgress()){
                dx+=e.getX()-startX;
                dy+=e.getY()-startY;
                invalidate();
            }
            startX=e.getX();startY=e.getY();
            return true;
        }
        if(bounds.width()<=0)return false;
        int a=e.getActionMasked();
        if(a==MotionEvent.ACTION_DOWN)getParent().requestDisallowInterceptTouchEvent(true);
        if(a==MotionEvent.ACTION_UP || a==MotionEvent.ACTION_CANCEL)getParent().requestDisallowInterceptTouchEvent(false);
        ratio=Math.max(0f,Math.min(1f,(e.getX()-bounds.left)/bounds.width()));
        invalidate();
        return true;
    }
}
