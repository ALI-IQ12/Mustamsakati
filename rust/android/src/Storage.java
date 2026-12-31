package iq.mustamsakati.paperstable;

import android.app.Activity;
import android.content.Context;
import android.graphics.Insets;
import android.os.Build;
import android.view.*;
import android.widget.*;
import java.io.File;

final class Storage {
    // A complete, separate directory is committed with a single rename on first launch.
    static File root(Context c){return new File(c.getFilesDir(),"studio-v5");}
    static void language(Context c){
        var pref=c.getSharedPreferences("language",0);
        if(!pref.contains("english")){
            String lang=c.getSharedPreferences("MainActivity",0).getString("language","ar");
            pref.edit().putBoolean("english","en".equals(lang)).apply();
        }
    }
    static void insets(Activity a){
        if(Build.VERSION.SDK_INT<36)return;
        View content=a.findViewById(android.R.id.content);
        a.getWindow().setDecorFitsSystemWindows(false);
        content.setOnApplyWindowInsetsListener((v,w)->{
            Insets pad=w.getInsets(WindowInsets.Type.displayCutout()|WindowInsets.Type.systemBars()|WindowInsets.Type.ime());
            v.setPadding(pad.left,pad.top,pad.right,pad.bottom);
            return w;
        });
        content.requestApplyInsets();
    }
    static void failed(Activity a){
        LinearLayout root=new LinearLayout(a);root.setOrientation(LinearLayout.VERTICAL);root.setGravity(Gravity.CENTER);
        root.setPadding(46,62,46,62);
        TextView text=new TextView(a);text.setTextSize(18);text.setGravity(Gravity.CENTER);
        text.setText(Words.en?"Could not import the library. Original files are still on this phone. Check free space and retry. Do not uninstall.":"تعذّر نقل المكتبة. ملفاتك الأصلية باقية على الهاتف. تأكّد من مساحة التخزين وأعد المحاولة. لا تحذف التطبيق.");
        root.addView(text,-1,-2);
        Button retry=new Button(a);retry.setText(Words.en?"Try again":"إعادة المحاولة");
        retry.setOnClickListener(v->a.recreate());root.addView(retry);
        a.setContentView(root);
    }
}
