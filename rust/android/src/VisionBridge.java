package iq.mustamsakati.rebuild;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.ColorSpace;
import android.graphics.ImageDecoder;
import android.util.Log;
import java.io.File;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.List;


/** Thin adapter to the unmodified engines pinned to v4.0.0 at build time.
 * No document data is logged. Native libraries are loaded on first use.
 */
public final class VisionBridge {
    private static volatile Context app;
    public static void init(Context ctx) { app=ctx.getApplicationContext(); }

    private static Bitmap bitmap(byte[] rgb,int w,int h) {
        int[] argb=new int[w*h];
        for(int i=0,j=0;i<argb.length;i++,j+=3)
            argb[i]=color(rgb,j);
        return Bitmap.createBitmap(argb,w,h,Bitmap.Config.ARGB_8888);
    }
    private static int color(byte[] src,int j){
        return 0xff000000|((src[j]&255)<<16)|((src[j+1]&255)<<8)|(src[j+2]&255);
    }
    public static int suggest(byte[] rgb,int w,int h){
        Bitmap sample=bitmap(rgb,w,h);
        try{return (int)PhotoInsights.inspect(sample).get("suggest");}
        finally{sample.recycle();}
    }
    // Return the actual v4 winner followed by ranked alternatives. A negative
    // confidence denotes a proposal that can never replace the primary result.
    public static synchronized float[] detect(byte[] rgb,int w,int h,boolean card,boolean batch){
        LocalVision.start(app);
        if(w<1 || h<1 || w>700 || h>700 || rgb.length!=3*w*h)
            throw new IllegalArgumentException("Invalid scan frame");
        int[] pixels=new int[w*h];
        for(int i=0;i<pixels.length;i++) pixels[i]=color(rgb,3*i);
        List<Geometry.Point[]> outlines;
        try{
            outlines=NativeEdges.outlines(rgb,w,h);
        }catch(RuntimeException | LinkageError failure){
            Log.w("MustamsakatiVision","Using line detector",failure);
            outlines=List.of();
        }
        DocumentDetector.Scan scan=DocumentDetector.scanPhoto(pixels,w,h,
            card?85.60/53.98:0,false,batch,outlines);
        List<Geometry.Quad> out=new ArrayList<>();
        boolean winner=!batch && scan.result().detected();
        if(winner)out.add(scan.result().quad());
        out.addAll(batch?scan.cards():scan.proposals());
        float[] values=new float[9*out.size()];
        int j=0;
        for(Geometry.Quad q:out){
            float confidence=j==0 && winner?(float)scan.result().confidence():-1;
            values[j++]=confidence;
            for(Geometry.Point p:q.points()){
                values[j++]=(float)p.x();values[j++]=(float)p.y();
            }
        }
        return values;
    }

    // V4 raster adapter avoids another full-sized ARGB image for filtering.
    public static void enhance(byte[] rgb,int w,int h,int shadows,int ink,int clarity,int spots,int color,int exposure,int haze){
        ScanProcessing.Raster raster=new ScanProcessing.Raster(){
            public void read(int y,int[] row){
                for(int x=0,j=y*w*3;x<w;x++,j+=3)row[x]=color(rgb,j);
            }
            public void write(int y,int[] row){
                for(int x=0,j=y*w*3;x<w;x++,j+=3){
                    rgb[j]=(byte)(row[x]>>16);rgb[j+1]=(byte)(row[x]>>8);rgb[j+2]=(byte)row[x];
                }
            }
        };
        CaptureLook.Balance balance=CaptureLook.balance(w,h,raster);
        if(balance.corroborated()&&balance.needed())CaptureLook.neutralize(w,h,raster,balance);
        ScanProcessing.apply(w,h,raster,new ScanProcessing.Settings(ink,shadows,haze,spots,Math.max(0,(color-50)*2),clarity));
        if(exposure!=50 || color<50){
            int shift=(exposure-50)*2;
            for(int j=0;j<rgb.length;j+=3){
                int y=((rgb[j]&255)*54+(rgb[j+1]&255)*183+(rgb[j+2]&255)*19)>>8;
                for(int c=0;c<3;c++){
                    int v=rgb[j+c]&255;
                    if(color<50)v=y+(v-y)*color/50;
                    rgb[j+c]=(byte)Math.max(0,Math.min(255,v+shift));
                }
            }
        }
    }

    // Android's decoder can subsample BEFORE allocating the complete photo.
    // Orientation is already applied. Transfer only a bounded sRGB raster.
    public static byte[] decode(String path,int limit)throws IOException{
        Bitmap b=ImageDecoder.decodeBitmap(ImageDecoder.createSource(new File(path)), (d,info,source)->{
            int w=info.getSize().getWidth(),h=info.getSize().getHeight();
            if(Math.min(w,h)<16 || (long)w*h>180000000L || Math.max(w,h)>32768)
                throw new IllegalArgumentException("Unsupported dimensions");
            double scale=Math.min(1.,(double)limit/Math.max(w,h));
            d.setTargetSize(Math.max(1,(int)Math.round(w*scale)),Math.max(1,(int)Math.round(h*scale)));
            d.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
            d.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB));
        });
        try{
            int w=b.getWidth(),h=b.getHeight();
            int[] line=new int[w];
            byte[] out=new byte[8+3*w*h];
            ByteBuffer.wrap(out).putInt(w).putInt(h);
            int i=8;
            for(int y=0;y<h;y++){
                b.getPixels(line,0,w,0,y,w,1);
                for(int v:line){
                    int a=v>>>24;
                    for(int shift=16;shift>=0;shift-=8)
                        out[i++]=(byte)((((v>>>shift)&255)*a+255*(255-a))/255);
                }
            }
            return out;
        }finally{b.recycle();}
    }
}
