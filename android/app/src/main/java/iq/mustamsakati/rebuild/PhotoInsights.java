package iq.mustamsakati.rebuild;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import java.util.*;

/** Local measurements only. Type and side are suggestions and always editable. */
final class PhotoInsights {
    private PhotoInsights(){}
    static int y(int p){return (54*((p>>>16)&255)+183*((p>>>8)&255)+19*(p&255))>>>8;}
    static double focus(Bitmap image){
        int w=image.getWidth(),h=image.getHeight();
        int[] data=new int[w*h];image.getPixels(data,0,w,0,0,w,h);
        double sum=0;
        for(int j=h/6+1;j<5*h/6-1;j++)for(int x=w/8+1;x<7*w/8-1;x++){
            int k=j*w+x;
            int lap=4*y(data[k])-y(data[k-1])-y(data[k+1])-y(data[k-w])-y(data[k+w]);
            sum+=Math.min(40000,lap*lap);
        }
        return sum/Math.max(1,w*h);
    }
    static double focus(byte[] jpeg){
        BitmapFactory.Options options=new BitmapFactory.Options();
        options.inJustDecodeBounds=true;
        BitmapFactory.decodeByteArray(jpeg,0,jpeg.length,options);
        options.inJustDecodeBounds=false;
        options.inSampleSize=1;
        while(Math.max(options.outWidth,options.outHeight)/options.inSampleSize>800) options.inSampleSize*=2;
        Bitmap b=BitmapFactory.decodeByteArray(jpeg,0,jpeg.length,options);
        if(b==null)return -1;
        try{
            double sharp=focus(b);
            var m=inspect(b);
            return sharp*((boolean)m.get("glare")?.68:1)*(.85+.0015*(int)m.get("lighting"));
        } finally{b.recycle();}
    }
    static long hash(Bitmap b){
        Bitmap tiny=Bitmap.createScaledBitmap(b,9,8,true);
        long bits=0;
        for(int j=0;j<8;j++)for(int i=0;i<8;i++)
            bits=(bits<<1)|(y(tiny.getPixel(i,j))>y(tiny.getPixel(i+1,j))?1:0);
        if(tiny!=b)tiny.recycle();
        return bits;
    }
    // Same spatial grid, luminance, thresholds and weighting as quality() in the approved preview.
    static Map<String,Object> quality(Bitmap b,double area){
        int w=b.getWidth(),h=b.getHeight();
        int[] l=new int[w*h],count=new int[16],hot=new int[16],block=new int[16];
        b.getPixels(l,0,w,0,0,w,h);
        for(int i=0;i<l.length;i++)l[i]=y(l[i]);
        int n=0,bright=0,peaks=0;
        double focus=0,sum=0;
        for(int j=1;j<h-1;j++)for(int i=1;i<w-1;i++){
            int a=j*w+i,t=l[a],k=j*4/h*4+i*4/w;
            n++;sum+=t;block[k]+=t;count[k]++;
            if(t>251){hot[k]++;bright++;}
            int d=Math.abs(4*t-l[a-1]-l[a+1]-l[a-w]-l[a+w]);
            focus+=Math.min(d*d,2200);if(d>32)peaks++;
        }
        n=Math.max(1,n);
        double mean=sum/n,low=255,high=0;
        boolean glare=false;
        List<Integer> zones=new ArrayList<>();
        for(int k=0;k<16;k++){
            double average=block[k]/(double)Math.max(count[k],1);
            low=Math.min(low,average);high=Math.max(high,average);
            boolean over=hot[k]>.27*count[k]&&bright<.24*n&&mean<225;
            if(over||average<60)zones.add(k);
            glare|=over;
        }
        int clarity=(int)Math.round(Math.min(100,Math.max(0,(Math.sqrt(focus/n)-1)*7+peaks*220.0/n)));
        int light=(int)Math.round(Math.max(0,100-Math.max(0,90-mean)*1.4-Math.max(0,mean-238)*2.5-Math.max(0,high-low-65)*.4));
        int crop=area<.16?52:area>.98?76:96;
        int score=(int)Math.round(Math.max(0,clarity*.44+light*.33+crop*.23-(glare?14:0)));
        return Map.of("ratio",(double)w/h,"fingerprint",hash(b),"crop",crop,"clarity",clarity,"lighting",light,
                "score",score,"glare",glare,"zones",zones);
    }
    static Map<String,Object> inspect(Bitmap b){
        Bitmap tiny=Bitmap.createScaledBitmap(b,120,80,true);
        int[] light=new int[12];
        int warm=0,blue=0,green=0,dark=0,white=0,bright=0,lines=0,texture=0;
        for(int j=0;j<80;j++)for(int i=0;i<120;i++){
            int p=tiny.getPixel(i,j),r=p>>16&255,g=p>>8&255,v=p&255,l=y(p);
            if(r>v+17)warm++; if(v>r+17)blue++; if(g>r+19 && g>v+8)green++;
            if(l<85)dark++; if(l>208 && Math.abs(r-v)<19)white++;
            if(l>=250)bright++;
            if(j>0 && Math.abs(l-y(tiny.getPixel(i,j-1)))>45)lines++;
            if(j>35 && i>12 && i<108 && Math.abs(l-y(tiny.getPixel(i-1,j)))>59)texture++;
            light[(j*3/80)*4+i/30]+=l;
        }
        if(tiny!=b)tiny.recycle();
        List<Integer> zones=new ArrayList<>();
        for(int i=0;i<12;i++)if(light[i]<800*76||light[i]>800*247&&bright<6300)zones.add(i);
        Arrays.sort(light);
        double ratio=(double)b.getWidth()/b.getHeight();
        int type=ratio<.93 && white>4200?8:ratio<1.18 && dark>2900?2:
                lines>1450 && warm>350?3:dark>4500?5:green>2000?4:
                warm>2200?1:blue>1750?0:white>7400 && ratio<1.4?8:0;
        int clarity=(int)Math.min(100,Math.round(Math.sqrt(focus(b))*5));
        return Map.of("zones",zones,"suggest",type,"reverse",texture>660,"clarity",clarity,
            "lighting",Math.max(0,100-(light[10]-light[1])/850),
            "glare",bright>610 && bright<6300 && light[10]-light[1]>32000);
    }
}
