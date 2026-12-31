package iq.mustamsakati.rebuild;

import android.graphics.*;
import java.io.IOException;
import java.security.GeneralSecurityException;
import java.util.Arrays;

/** One instance for one export. The public trial never keeps a password. */
public final class PdfOptions {
    private final PdfPassword security;
    private final String stamp;
    public PdfOptions(char[] password,String mark)throws IOException {
        try{security=password.length==0?null:new PdfPassword(password);}
        finally{Arrays.fill(password,'\0');}
        stamp=mark.trim();
        if(stamp.isEmpty() && security==null)throw new IOException("No export option");
    }
    public String dictionary(){return security==null?"":security.dictionary();}
    public String trailer(int id){return security==null?"":security.trailer(id);}
    public byte[] stream(byte[] data)throws IOException,GeneralSecurityException {
        if(security==null)return data;
        byte[] iv=security.newIv(),out=new byte[(int)security.encryptedLength(data.length)];
        System.arraycopy(iv,0,out,0,iv.length);
        int n=security.stream(iv).doFinal(data,0,data.length,out,iv.length);
        if(n+iv.length!=out.length)throw new IOException("PDF stream length");
        return out;
    }
    public boolean marked(){return !stamp.isEmpty();}
    // Flatten shaped Arabic text into each raster. No font substitution or
    // mirrored letters in third-party PDF readers. No edits to saved originals.
    public byte[] overlay(int width,int height) {
        if(!marked())return new byte[0];
        Bitmap b=Bitmap.createBitmap(width,height,Bitmap.Config.ALPHA_8);
        try{
            Canvas c=new Canvas(b);
            draw(c,width,height,stamp,Color.WHITE);
            java.nio.ByteBuffer bytes=java.nio.ByteBuffer.allocate(b.getByteCount());
            b.copyPixelsToBuffer(bytes);
            if(b.getRowBytes()==width)return bytes.array();
            byte[] result=new byte[width*height];
            for(int y=0;y<height;y++)System.arraycopy(bytes.array(),y*b.getRowBytes(),result,y*width,width);
            return result;
        }finally{b.recycle();}
    }
    public static void draw(Canvas c,float width,float height,String stamp,int color){
        c.save();c.clipRect(0,0,width,height);
            Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
            p.setTextAlign(Paint.Align.CENTER);
            p.setTypeface(Typeface.DEFAULT_BOLD);
            p.setTextSize(100);
            p.setTextSize(Math.min(Math.min(width,height)*.113f,
                .77f*width*100/Math.max(1,p.measureText(stamp))));
            p.setColor(color);
            c.rotate(-24,width*.5f,height*.5f);
            c.drawText(stamp,width*.5f,height*.5f-(p.ascent()+p.descent())*.5f,p);
        c.restore();
    }
}
