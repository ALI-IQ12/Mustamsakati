package iq.mustamsakati.paperstable;
import android.content.*;
import android.database.*;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.*;

// Android content URI adapter. Only one camera target and read-only PDF exports.
public final class Transfer extends ContentProvider {
    static Uri uri(String name){return Uri.parse("content://iq.mustamsakati.rebuild.transfer/"+name);}
    private File file(Uri uri) {
        String n=uri.getLastPathSegment();
        if(n==null || !n.matches("capture[0-9]+[.]jpg|(?:print|locked)[0-9]+[.]pdf"))throw new IllegalArgumentException();
        return new File(Storage.root(getContext()),n);
    }
    public boolean onCreate(){return true;}
    public String getType(Uri uri){return file(uri).getName().endsWith(".pdf")?"application/pdf":"image/jpeg";}
    public ParcelFileDescriptor openFile(Uri uri,String mode)throws FileNotFoundException {
        File f=file(uri);
        if(!mode.equals("r") && !f.getName().endsWith(".jpg"))throw new FileNotFoundException();
        return ParcelFileDescriptor.open(f,ParcelFileDescriptor.parseMode(mode));
    }
    public Cursor query(Uri uri,String[] cols,String s,String[] a,String sort){
        File f=file(uri);
        if(cols==null)cols=new String[]{OpenableColumns.DISPLAY_NAME,OpenableColumns.SIZE};
        MatrixCursor out=new MatrixCursor(cols);
        MatrixCursor.RowBuilder row=out.newRow();
        for(String k:cols)row.add(OpenableColumns.DISPLAY_NAME.equals(k)?f.getName():OpenableColumns.SIZE.equals(k)?(Object)f.length():null);
        return out;
    }
    public Uri insert(Uri u,ContentValues v){throw new UnsupportedOperationException();}
    public int delete(Uri u,String s,String[] a){throw new UnsupportedOperationException();}
    public int update(Uri u,ContentValues v,String s,String[] a){throw new UnsupportedOperationException();}
}
