package iq.mustamsakati.paperstable;

import android.graphics.Bitmap;

/** Events at gesture boundaries. The UI never waits for disk or PDF writes. */
interface CanvasEvents {
    boolean ready();
    Bitmap image(String key);
    void place(PaperView view,int sheet,int index,float x,float y);
    void send(String tag,String data);
}
