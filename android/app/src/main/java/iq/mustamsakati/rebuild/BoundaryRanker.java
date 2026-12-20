package iq.mustamsakati.rebuild;

import iq.mustamsakati.rebuild.Geometry.Point;

/**
 * Local 9-12-6-1 perimeter classifier from the mobile preview (model.js).
 * Only scores proposed contours. It cannot synthesize a new corner.
 */
final class BoundaryRanker {
    private BoundaryRanker() {}
    private static final double[][][] WEIGHTS = {
        {
            {-1.495147, 0.0, 0.1149959, -0.586744, -0.0, 0.4497529, 0.7872672, 0.6181888, 0.5165096, 0.0, 1.0023954, -0.6579278},
            {0.2332575, 0.0, -0.0150089, -0.0314262, -0.0, 0.0772581, -0.0244784, -0.0563988, -0.2741194, 0.0, -0.2967028, 0.0680589},
            {-0.4481791, -0.0, 2.2897584, 2.5724224, -0.0, 2.7291668, 2.8007379, 1.9115123, -0.7890095, -0.0, 0.9316018, 2.5102972},
            {0.1673511, -0.0, 0.1222476, 0.1152522, 0.0, 0.3224745, -0.3512126, 0.0255793, -0.0839358, 0.0, -0.4336682, -0.0453674},
            {0.1991162, -0.0, -0.1797787, -0.1794588, 0.0, -0.2737711, 0.0279624, -0.1314263, -0.0132831, 0.0, 0.1879554, 0.2578333},
            {0.0359615, 0.0, 0.0315062, 0.0804925, -0.0, -0.0509474, 0.0531398, 0.0202309, -0.2947606, -0.0, -0.9715747, -0.2558898},
            {-1.0769027, 0.0, -0.0465365, 0.0390046, 0.0, 0.2569412, 0.2897289, 0.0388668, 0.3713293, 0.0, -0.5165497, -0.5257078},
            {0.2509933, 0.0, 0.5366055, 0.617141, -0.0, -0.3497663, -0.4088174, 0.2581904, 0.5784927, -0.0, -0.5653944, 1.1295378},
            {1.235334, -0.0, -0.6810924, 0.0263781, 0.0, 0.3154297, 0.2031127, -0.6270035, 0.5429913, -0.0, -0.8160133, 0.1267556},
        },
        {
            {-0.037491, 1.5841739, 1.1574989, 2.0332866, 0.6972307, 1.6651911},
            {0.0, -0.0, 0.0, -0.0, 0.0, 0.0},
            {0.1063124, 0.8537592, 0.4587547, 1.0915004, 0.3898835, 0.7650221},
            {-0.0248412, 1.8825754, 1.523886, 1.939488, 1.3152806, 1.7111781},
            {0.0, -0.0, 0.0, 0.0, 0.0, 0.0},
            {-0.0, 1.9184095, 1.1815576, 2.2399043, 1.0348997, 2.3642568},
            {-0.2632755, 1.4231223, 0.9864213, 1.6772626, 1.0578019, 1.2005546},
            {-0.2682246, 0.9654776, 1.0296916, 1.0223324, 0.9526413, 1.2728407},
            {-0.2018344, -0.379816, -0.0395822, -0.4399338, -0.059572, -0.378312},
            {0.0, 0.0, -0.0, 0.0, 0.0, 0.0},
            {-0.1881041, 0.9524089, 0.6009064, 1.1771724, 0.7208366, 0.7266911},
            {-0.0009773, 1.261868, 1.1365395, 1.6152368, 0.8821522, 1.5400768},
        },
        {
            {-0.2261895},
            {-2.8936654},
            {-1.2094646},
            {-2.5144934},
            {-0.7212641},
            {-2.0302999},
        },
    };
    private static final double[][] BIASES = {
        {-0.0041286, -0.2968532, 0.1110086, 0.2761688, -0.3073854, -0.4374696, -0.1745537, -0.0339988, 0.339825, -0.3549422, 0.0144857, 0.3860873},
        {-0.0138872, -0.5895343, -0.6771341, -0.6834278, -0.5697122, -0.6457274},
        {3.0060263},
    };

    static volatile java.util.function.ToDoubleFunction<double[]> inference=BoundaryRanker::reference;

    static double probability(double[] values) { return inference.applyAsDouble(values); }

    static double reference(double[] values) {
        for(int layer=0;layer<WEIGHTS.length;layer++){
            double[] next=BIASES[layer].clone();
            for(int i=0;i<values.length;i++){
                for(int j=0;j<next.length;j++) next[j]+=values[i]*WEIGHTS[layer][i][j];
            }
            if(next.length==1)return 1/(1+Math.exp(-next[0]));
            for(int j=0;j<next.length;j++) next[j]=Math.max(0,next[j]);
            values=next;
        }
        throw new AssertionError("Missing output layer");
    }

    private record Probe(int[] grey, int w, int h, double x, double y, double dx, double dy) {
        int at(double distance){
            int i=Math.max(0,Math.min(w-1,(int)Math.round(x+distance*dx)));
            int j=Math.max(0,Math.min(h-1,(int)Math.round(y+distance*dy)));
            return grey[j*w+i];
        }
    }

    static double score(Point[] p,int[] grey,int w,int h,double ratio){
        double[] length=new double[4];
        for(int i=0;i<4;i++)length[i]=p[i].distance(p[(i+1)%4]);
        double shape=(length[0]+length[2])/(length[1]+length[3]);
        double area=Geometry.area(p)/(w*h);
        double deviation=Math.abs(Math.log(Math.max(shape,1/shape)/ratio));
        double angle=0,matches=0,weak=1,edge=0,inside=0,outside=0,outer=0;
        double step=Math.max(2,Math.min(w,h)*.011);
        for(int i=0;i<4;i++){
            Point a=p[i],b=p[(i+1)%4],c=p[(i+2)%4];
            double dx=b.x()-a.x(),dy=b.y()-a.y(),support=0;
            angle+=Math.abs((c.x()-b.x())*dx+(c.y()-b.y())*dy)/(length[i]*length[(i+1)%4])/4;
            for(int k=1;k<=24;k++){
                Probe sample=new Probe(grey,w,h,a.x()+dx*k/25,a.y()+dy*k/25,
                        -dy*step/length[i],dx*step/length[i]);
                double di=Math.abs(sample.at(1.2)-sample.at(-1.2));
                double dj=Math.abs(sample.at(2.5)-sample.at(-2.5));
                support+=Math.min(1,(di+dj)/32)/24;
                edge+=Math.min(1,di/85)/96;
                inside+=Math.min(1,Math.abs(sample.at(2)-sample.at(5))/45.0)/96;
                outside+=Math.min(1,Math.abs(sample.at(-2)-sample.at(-5))/45.0)/96;
                int last=sample.at(-3),diff=0;
                for(int j=5;j<40;j+=3){
                    int v=sample.at(-j);diff=Math.max(diff,Math.abs(last-v));last=v;
                }
                outer+=Math.min(1,diff/45.0)/96;
            }
            matches+=support/4;
            weak=Math.min(weak,support);
        }
        double ml=probability(new double[]{area,deviation,angle,matches,weak,edge,inside,outside,outer});
        return .23*ml+.42*Math.sqrt(area)+.19*matches+.14*weak-.25*deviation-.2*angle;
    }
}
