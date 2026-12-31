package iq.mustamsakati.rebuild;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.List;

/** Receives RGB at the same resolution as the line detector (long side <=700). */
final class NativeEdges {
    static { System.loadLibrary("paper_edges"); }
    private NativeEdges() {}
    static native int[] coordinates(byte[] rgb,int width,int height);

    static List<Geometry.Point[]> outlines(byte[] rgb,int width,int height) {
        if(Math.min(width,height)<36) return List.of();
        int[] xy=coordinates(rgb,width,height);
        if(xy==null || xy.length%8!=0) throw new IllegalStateException("Invalid contour output");
        List<Geometry.Point[]> result=new ArrayList<>(xy.length/8);
        for(int i=0;i<xy.length;i+=8){
            Geometry.Point[] q=new Geometry.Point[4];
            double x=0,y=0;
            for(int k=0;k<4;k++){
                int u=xy[i+2*k], v=xy[i+2*k+1];
                if(u<0 || v<0 || u>=width || v>=height) throw new IllegalStateException("Outside image");
                q[k]=new Geometry.Point(u,v);
                x+=u;y+=v;
            }
            final double cx=x/4,cy=y/4;
            Arrays.sort(q,Comparator.comparingDouble(p->Math.atan2(p.y()-cy,p.x()-cx)));
            result.add(q);
        }
        return result;
    }
}
