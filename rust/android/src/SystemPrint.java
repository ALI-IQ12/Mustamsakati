package iq.mustamsakati.paperstable;
import android.app.Activity;
import android.os.*;
import android.print.*;
import java.io.*;

final class SystemPrint extends PrintDocumentAdapter {
    private final File file;
    static void start(Activity a,String name){
        File file=new File(Storage.root(a),name);
        new Thread(()->{
            PrintAttributes.Builder attrs=new PrintAttributes.Builder()
                .setMinMargins(PrintAttributes.Margins.NO_MARGINS);
            try(ParcelFileDescriptor fd=ParcelFileDescriptor.open(file,ParcelFileDescriptor.MODE_READ_ONLY);
                android.graphics.pdf.PdfRenderer pdf=new android.graphics.pdf.PdfRenderer(fd);
                android.graphics.pdf.PdfRenderer.Page page=pdf.openPage(0)){
                int w=page.getWidth(), h=page.getHeight();
                PrintAttributes.MediaSize paper=Math.min(w,h)<500 ? PrintAttributes.MediaSize.ISO_A5 :
                    (Math.max(w,h)<816?PrintAttributes.MediaSize.NA_LETTER:PrintAttributes.MediaSize.ISO_A4);
                attrs.setMediaSize(w>h?paper.asLandscape():paper.asPortrait());
            }catch(IOException | RuntimeException ignored){ /* let the system choose */ }
            a.runOnUiThread(()->{
                if(!a.isFinishing() && !a.isDestroyed())
                    a.getSystemService(PrintManager.class).print(name,new SystemPrint(file),attrs.build());
            });
        }).start();
    }
    private SystemPrint(File f){file=f;}
    public void onLayout(PrintAttributes oldAttrs,PrintAttributes attrs,CancellationSignal cancel,LayoutResultCallback cb,Bundle b){
        if(cancel.isCanceled()){cb.onLayoutCancelled();return;}
        cb.onLayoutFinished(new PrintDocumentInfo.Builder(file.getName()).setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT)
            .setPageCount(PrintDocumentInfo.PAGE_COUNT_UNKNOWN).build(),false);
    }
    public void onWrite(PageRange[] ranges,ParcelFileDescriptor dest,CancellationSignal cancel,WriteResultCallback cb){
        new Thread(()->{
            try(InputStream in=new FileInputStream(file);OutputStream out=new FileOutputStream(dest.getFileDescriptor())){
                Host.copy(in,out,Long.MAX_VALUE);
                if(cancel.isCanceled())cb.onWriteCancelled();else cb.onWriteFinished(new PageRange[]{PageRange.ALL_PAGES});
            }catch(IOException ex){cb.onWriteFailed(null);}
        }).start();
    }
}
