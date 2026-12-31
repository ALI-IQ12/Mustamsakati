package iq.mustamsakati.paperstable;
import android.app.*;
import android.os.ParcelFileDescriptor;
import android.graphics.*;
import android.graphics.pdf.*;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.util.concurrent.*;
import static iq.mustamsakati.paperstable.Words.tr;

/** Only visible pages are rasterized. The temporary overview never enters the archive. */
final class Sheets extends BaseAdapter {
    private final ExecutorService queue=Executors.newSingleThreadExecutor();
    private final Host host;
    private final File file;
    private PdfRenderer pdf;
    private int count;
    private float[] ratios;
    private volatile boolean closed;
    Sheets(Host host,String file){
        this.host=host;this.file=new File(Storage.root(host),file);
    }
    void show(){
        StudioSheet panel=new StudioSheet(host.panels,R.drawable.layers_2,"كل الأوراق");
        ListView list=new ListView(host);
        list.setDivider(new android.graphics.drawable.ColorDrawable(panel.s.fill));
        list.setDividerHeight(panel.dp(13));list.setBackground(panel.shape(panel.s.fill,16,0));
        list.setPadding(panel.gap,panel.gap,panel.gap,panel.gap);
        list.setClipToOutline(true);list.setVerticalScrollBarEnabled(false);
        panel.custom(list,panel.screenHeight()*7/10);
        panel.onClose(()->{closed=true;queue.execute(()->{if(pdf!=null)pdf.close();file.delete();});queue.shutdown();});
        list.setOnItemClickListener((a,v,i,n)->panel.commit(()->host.send("sheet:"+i,"")));
        panel.show();
        queue.execute(()->{
            try{
                pdf=new PdfRenderer(ParcelFileDescriptor.open(file,ParcelFileDescriptor.MODE_READ_ONLY));
                count=pdf.getPageCount();ratios=new float[count];
                host.runOnUiThread(()->{if(!closed)list.setAdapter(this);});
            }catch(Exception failure){host.runOnUiThread(()->{if(closed)return;panel.dismiss();Toast.makeText(host,tr("تعذّرت المعاينة"),Toast.LENGTH_SHORT).show();});}
        });
    }
    public int getCount(){return count;}
    public Object getItem(int i){return i;}
    public long getItemId(int i){return i;}
    public View getView(int i,View existing,ViewGroup parent){
        ImageView tile=existing==null?new ImageView(host):(ImageView)existing;
        int actual=parent.getWidth()-parent.getPaddingLeft()-parent.getPaddingRight();
        int display=actual>0?actual:320,width=Math.min(1000,Math.max(320,display));
        String request=i+"@"+display;
        if(request.equals(tile.getTag()))return tile;
        tile.setImageDrawable(null);tile.setContentDescription(tr("الصفحة")+" "+(i+1));tile.setTag(request);
        float ratio=ratios[i]==0?1.414f:ratios[i];
        int expected=Math.round(display*ratio);
        if(existing==null||tile.getLayoutParams().height!=expected)
            tile.setLayoutParams(new AbsListView.LayoutParams(-1,expected));
        if(!closed)queue.execute(()->{
            if(closed)return;
            try(PdfRenderer.Page p=pdf.openPage(i)){
                Bitmap art=Bitmap.createBitmap(width,width*p.getHeight()/p.getWidth(),Bitmap.Config.ARGB_8888);
                art.eraseColor(Color.WHITE);
                p.render(art,null,null,PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY);
                host.runOnUiThread(()->{
                    if(!closed&&request.equals(tile.getTag())){
                        tile.setImageBitmap(art);
                        ratios[i]=art.getHeight()/(float)width;
                        int h=Math.round(display*ratios[i]);
                        if(tile.getLayoutParams().height!=h){tile.getLayoutParams().height=h;tile.requestLayout();}
                    }
                });
            }catch(RuntimeException failure){
                host.runOnUiThread(()->{
                    if(!closed&&request.equals(tile.getTag())){
                        tile.setTag(null);
                        Toast.makeText(host,tr("تعذّرت المعاينة"),Toast.LENGTH_SHORT).show();
                    }
                });
            }
        });
        return tile;
    }
    static void ruler(Activity host){
        String name="ruler.pdf";
        PdfDocument doc=new PdfDocument();
        try(FileOutputStream out=new FileOutputStream(new File(Storage.root(host),name))){
            PdfDocument.Page page=doc.startPage(new PdfDocument.PageInfo.Builder(595,842,1).create());
            Canvas c=page.getCanvas();Paint ink=new Paint(3);
            ink.setTextSize(17);ink.setTextAlign(Paint.Align.CENTER);
            c.drawText("100 mm   /   100%",297,130,ink);ink.setTextSize(10);
            float mm=72f/25.4f,x=297-50*mm;
            c.drawLine(x,200,x+100*mm,200,ink);
            for(int i=0;i<=100;i++){
                float pos=x+i*mm;
                ink.setStrokeWidth(i%10==0?.9f:.4f);
                c.drawLine(pos,200,pos,200-(i%10==0?28:i%5==0?20:10),ink);
                if(i%10==0)c.drawText(""+i,pos,218,ink);
            }
            doc.finishPage(page);doc.writeTo(out);
        }catch(IOException err){Toast.makeText(host,tr("تعذّرت الطباعة"),Toast.LENGTH_SHORT).show();return;}
        finally{doc.close();}
        SystemPrint.start(host,name);
    }
}
