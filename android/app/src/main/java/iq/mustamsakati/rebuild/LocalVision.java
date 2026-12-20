package iq.mustamsakati.rebuild;

import android.content.Context;
import android.graphics.Bitmap;
import android.util.Log;
import java.io.*;
import java.nio.*;
import java.util.*;
import org.opencv.android.OpenCVLoader;
import org.opencv.android.Utils;
import org.opencv.core.*;
import org.opencv.imgproc.Imgproc;
import org.tensorflow.lite.Interpreter;

/** Process-wide CPU inference, invoked only by the serial image worker. */
final class LocalVision {
    private static Interpreter model;
    private static boolean started, cv;
    private static long runs, passes;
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
            runs=0;
            BoundaryRanker.inference=LocalVision::predict;
        }catch(Exception|LinkageError failure){
            if(model!=null)model.close();
            model=null;
            Log.w(TAG,"Using reference classifier",failure);
        }
        try{cv=OpenCVLoader.initLocal();}catch(LinkageError|RuntimeException e){Log.w(TAG,"OpenCV not available",e);}
        Log.i(TAG,"LiteRT="+(model!=null)+" OpenCV="+cv);
    }
    static synchronized double predict(double[] features) {
        if(model!=null)try{
            float[][] input=new float[1][9],output=new float[1][1];
            for(int i=0;i<9;i++)input[0][i]=(float)features[i];
            model.run(input,output);
            if(!Float.isFinite(output[0][0]))throw new IllegalStateException("Invalid model output");
            runs++;
            return output[0][0];
        } catch(RuntimeException|LinkageError e){
            model.close();model=null;
            Log.w(TAG,"Inference unavailable",e);
        }
        return BoundaryRanker.reference(features);
    }
    static synchronized Map<String,Object> stats(){
        return Map.of("lite",model!=null,"cv",cv,"runs",runs,"passes",passes);
    }

    static List<Geometry.Point[]> outlines(Bitmap image){
        List<Geometry.Point[]> out=new ArrayList<>();
        if(!cv||Math.min(image.getWidth(),image.getHeight())<36)return out;
        Mat src=new Mat(),gray=new Mat(),mask=new Mat(),kernel=new Mat(3,3,CvType.CV_8UC1,new Scalar(1));
        try{
            Utils.bitmapToMat(image,src);
            Imgproc.cvtColor(src,gray,Imgproc.COLOR_RGBA2GRAY);
            Imgproc.GaussianBlur(gray,gray,new Size(5,5),0);
            for(int threshold:new int[]{16,45,94}){
                Imgproc.Canny(gray,mask,.4*threshold,threshold);
                Imgproc.morphologyEx(mask,mask,Imgproc.MORPH_CLOSE,kernel);
                collect(mask,out);
            }
            for(int mode:new int[]{Imgproc.THRESH_BINARY,Imgproc.THRESH_BINARY_INV}){
                Imgproc.threshold(gray,mask,0,255,mode|Imgproc.THRESH_OTSU);
                collect(mask,out);
            }
            Imgproc.adaptiveThreshold(gray,mask,255,Imgproc.ADAPTIVE_THRESH_GAUSSIAN_C,Imgproc.THRESH_BINARY,35,5);
            collect(mask,out);
            passes++;
        }catch(RuntimeException|LinkageError e){Log.w(TAG,"Using line detector",e);}
        finally{src.release();gray.release();mask.release();kernel.release();}
        return out;
    }

    private static void collect(Mat mask,List<Geometry.Point[]> out){
        List<MatOfPoint> all=new ArrayList<>();
        Mat hierarchy=new Mat();
        MatOfPoint2f curve=new MatOfPoint2f(),poly=new MatOfPoint2f();
        try{
            Imgproc.findContours(mask,all,hierarchy,Imgproc.RETR_LIST,Imgproc.CHAIN_APPROX_SIMPLE);
            for(MatOfPoint contour:all){
                double area=Imgproc.contourArea(contour)/mask.total();
                if(area<.032||area>.985)continue;
                curve.fromArray(contour.toArray());
                double len=Imgproc.arcLength(curve,true);
                for(double eps:new double[]{.016,.032,.05}){
                    Imgproc.approxPolyDP(curve,poly,len*eps,true);
                    if(poly.total()!=4)continue;
                    Point[] p=poly.toArray();
                    double cx=(p[0].x+p[1].x+p[2].x+p[3].x)/4,cy=(p[0].y+p[1].y+p[2].y+p[3].y)/4;
                    Arrays.sort(p,Comparator.comparingDouble(a->Math.atan2(a.y-cy,a.x-cx)));
                    Geometry.Point[] q=new Geometry.Point[4];
                    for(int i=0;i<4;i++)q[i]=new Geometry.Point(p[i].x,p[i].y);
                    out.add(q);
                    if(out.size()>=96)return;
                    break;
                }
            }
        }finally{for(Mat m:all)m.release();hierarchy.release();curve.release();poly.release();}
    }
}
