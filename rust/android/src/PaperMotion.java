package iq.mustamsakati.paperstable;

/** Millimetre positions from Rust's print plan. No bitmap work in a gesture. */
final class PaperMotion {
    private static final int HEADER=7, STRIDE=7;
    private final float[] plan;
    final float width,height,inset,guideStart,guideEnd;
    final int count;
    float radius;
    final float gap;
    private float gapDelta;
    float left,top,scale,zoom=1f;
    int active=-1,collision=-1;
    private float startX,startY,grabX,grabY;

    PaperMotion(float[] data){
        if(data.length<HEADER+STRIDE || (data.length-HEADER)%STRIDE!=0)
            throw new IllegalArgumentException("Card plan");
        plan=data;
        width=data[0];height=data[1];radius=data[2];
        inset=data[3];guideStart=data[4];guideEnd=data[5];
        gap=data[6];
        count=(data.length-HEADER)/STRIDE;
    }
    // Each slot contains the moved position plus its automatic origin.
    // A change in spacing resets manual placements. An unchanged value
    // must restore them, even after a preview of another spacing.
    float x(int i){
        int j=HEADER+i*STRIDE;
        if(gapDelta==0)return plan[j];
        int first=i,last=i;
        while(first>0 && plan[HEADER+(first-1)*STRIDE+6]==plan[j+6])first--;
        while(last+1<count && plan[HEADER+(last+1)*STRIDE+6]==plan[j+6])last++;
        return plan[j+5]+((first+last)*.5f-i)*gapDelta;
    }
    float y(int i){
        int j=HEADER+i*STRIDE;
        if(gapDelta==0)return plan[j+1];
        float y=plan[j+6];
        int row=0;
        for(int k=1;k<=i;k++)if(plan[HEADER+k*STRIDE+6]!=plan[HEADER+(k-1)*STRIDE+6])row++;
        return y+row*gapDelta;
    }
    boolean spacing(int halves){
        if(active>=0)return false;
        float next=halves*.5f-gap;
        if(next==gapDelta)return false;
        gapDelta=next;
        // Repagination belongs to Rust on release. Do not show a clipped face.
        for(int i=0;i<count;i++)if(x(i)<0||x(i)+w(i)>width||y(i)+h(i)>height-plan[HEADER+6]+.001f){
            gapDelta=0;
            break;
        }
        return true;
    }
    float w(int i){return plan[HEADER+i*STRIDE+2];}
    float h(int i){return plan[HEADER+i*STRIDE+3];}
    int source(int i){return (int)plan[HEADER+i*STRIDE+4];}
    private void set(float x,float y){
        plan[HEADER+active*STRIDE]=x;
        plan[HEADER+active*STRIDE+1]=y;
    }
    static float clamp(float x,float lower,float upper){return Math.max(lower,Math.min(x,upper));}
    float base;
    private int vw,vh;
    void fit(int viewWidth,int viewHeight){
        vw=viewWidth;vh=viewHeight;
        base=Math.min(vw/width,vh/height);
        scale=base;zoom=1;pan(0,0);
    }
    void pan(float l,float t){
        float dx=vw-width*scale,dy=vh-height*scale;
        left=dx>=0?dx/2:clamp(l,dx,0);
        top=dy>=0?dy/2:clamp(t,dy,0);
    }
    void zoomAt(float prevX,float prevY,float x,float y,float factor){
        if(scale<=0)return;
        float old=scale;
        zoom=clamp(zoom*factor,1f,4f);scale=base*zoom;
        pan(x-(prevX-left)*scale/old,y-(prevY-top)*scale/old);
    }
    int begin(float px,float py){
        cancel();
        if(scale<=0 || gapDelta!=0)return -1;
        float u=(px-left)/scale,v=(py-top)/scale;
        for(int i=count-1;i>=0;i--){
            if(u<x(i)||u>x(i)+w(i)||v<y(i)||v>y(i)+h(i))continue;
            active=i;startX=x(i);startY=y(i);
            grabX=px;grabY=py;
            break;
        }
        return active;
    }
    void move(float px,float py){
        if(active<0)return;
        float l=clamp(startX+(px-grabX)/scale,inset,width-w(active)-inset);
        float t=clamp(startY+(py-grabY)/scale,inset,height-h(active)-inset);
        set(l,t);
        collision=-1;
        for(int i=0;i<count;i++){
            if(i!=active && l<x(i)+w(i)-.0001f && l+w(active)>x(i)+.0001f &&
                    t<y(i)+h(i)-.0001f && t+h(active)>y(i)+.0001f){
                collision=i;
                break;
            }
        }
    }
    boolean finish(){
        if(active<0 || collision>=0){cancel();return false;}
        boolean changed=x(active)!=startX||y(active)!=startY;
        active=-1;
        return changed;
    }
    void cancel(){
        if(active>=0)set(startX,startY);
        active=collision=-1;
    }
}
