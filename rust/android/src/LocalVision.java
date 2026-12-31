package iq.mustamsakati.rebuild;

import android.content.Context;
import android.util.Log;
import java.io.*;
import java.nio.*;
import org.tensorflow.lite.Interpreter;

/** LiteRT path adapted from Mustamsakati v4.0.0. Process-wide CPU inference, invoked only by the serial image worker. */
final class LocalVision {
    private static Interpreter model;
    private static boolean started;
    private static final String TAG="MustamsakatiVision";

    static synchronized void start(Context ctx) {
        if(started)return;
        started=true;
        try(InputStream in=ctx.getAssets().open("boundary.tflite")){
            ByteArrayOutputStream out=new ByteArrayOutputStream();
            byte[] part=new byte[4096];
            for(int n;(n=in.read(part))!=-1;)out.write(part,0,n);
            byte[] bytes=out.toByteArray();
            ByteBuffer data=ByteBuffer.allocateDirect(bytes.length).order(ByteOrder.nativeOrder());
            data.put(bytes).rewind();
            model=new Interpreter(data,new Interpreter.Options().setNumThreads(1));
            for(int i=0;i<8;i++){
                double[] test={.13*i,.2,.16,.91,.15*i,.34,.22,.19,.8};
                double expected=BoundaryRanker.reference(test);
                if(Math.abs(predict(test)-expected)>.0001)throw new IOException("model mismatch");
            }
            BoundaryRanker.inference=LocalVision::predict;
        }catch(Exception|LinkageError failure){
            if(model!=null)model.close();
            model=null;
            Log.w(TAG,"Using reference classifier",failure);
        }
    }
    static synchronized double predict(double[] features) {
        if(model!=null)try{
            float[][] input=new float[1][9],output=new float[1][1];
            for(int i=0;i<9;i++)input[0][i]=(float)features[i];
            model.run(input,output);
            if(!Float.isFinite(output[0][0]))throw new IllegalStateException("Invalid model output");
            return output[0][0];
        } catch(RuntimeException|LinkageError e){
            model.close();model=null;
            Log.w(TAG,"Inference unavailable",e);
        }
        return BoundaryRanker.reference(features);
    }
}
