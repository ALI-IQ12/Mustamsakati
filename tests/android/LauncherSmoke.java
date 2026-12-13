package iq.mustamsakati.rebuild.smokecheck;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import java.lang.reflect.Method;

/** For a disposable test device only. Does not access user scans. */
public final class LauncherSmoke extends Instrumentation {
    @Override public void onCreate(Bundle args) { super.onCreate(args); start(); }
    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            Context target = getTargetContext();
            Class<?> type = Class.forName("iq.mustamsakati.rebuild.LauncherIcon", true, target.getClassLoader());
            Method selected = type.getDeclaredMethod("selected", Context.class);
            Method apply = type.getDeclaredMethod("apply", Context.class, String.class);
            selected.setAccessible(true);
            apply.setAccessible(true);
            String original=(String)selected.invoke(null,target);
            Intent launcher = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
                    .setPackage(target.getPackageName());
            try {
                for (String color : new String[]{"blue","violet","jade","coral","amber","rose","cyan","graphite"}) {
                    apply.invoke(null,target,color);
                    var activities = target.getPackageManager().queryIntentActivities(launcher,0);
                    if (activities.size()!=1 || !activities.get(0).activityInfo.name.endsWith(".Printer_"+color)
                            || !selected.invoke(null,target).equals(color)) throw new AssertionError("launcher "+color);
                    int icon=activities.get(0).activityInfo.getIconResource();
                    if(!target.getResources().getResourceEntryName(icon).equals("icon_"+color))throw new AssertionError("resource "+color);
                }
            } finally {apply.invoke(null,target,original);}
            result.putString("result","Android "+android.os.Build.VERSION.SDK_INT+": all eight tints resolve individually, restored "+original);
            finish(Activity.RESULT_OK,result);
        } catch(Throwable error) {
            result.putString("error",android.util.Log.getStackTraceString(error));
            finish(Activity.RESULT_CANCELED,result);
        }
    }
}
