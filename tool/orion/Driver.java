package demo.orion.form;

import android.app.Instrumentation;
import android.app.UiAutomation;
import android.graphics.Bitmap;
import android.graphics.Rect;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.KeyEvent;
import java.nio.charset.StandardCharsets;
import java.util.*;
import org.json.JSONObject;

public class Driver extends Instrumentation {
    UiAutomation ui;
    JSONObject app;
    public void onCreate(Bundle b) { super.onCreate(b); start(); }

    static void waitMs(long ms) { SystemClock.sleep(ms); }
    void log(String text) {
        Bundle b = new Bundle(); b.putString("step",text); sendStatus(1,b);
    }
    static String value(CharSequence s) { return s==null?"":s.toString(); }
    static String text(AccessibilityNodeInfo n) {
        return (value(n.getText())+" "+value(n.getContentDescription())+" "+value(n.getHintText())).trim();
    }
    void visit(AccessibilityNodeInfo n,List<AccessibilityNodeInfo> all) {
        if (n==null) return;
        all.add(n);
        for(int i=0;i<n.getChildCount();i++) visit(n.getChild(i),all);
    }
    List<AccessibilityNodeInfo> nodes() {
        var all=new ArrayList<AccessibilityNodeInfo>();
        visit(ui.getRootInActiveWindow(),all);
        return all;
    }
    void dump() {
        var all=nodes(); StringBuilder b=new StringBuilder();
        for (var n:all) {
            if (b.length()>3500) break;
            String x=text(n);
            if (x.length()>72) x=x.substring(0,72);
            if (!x.isEmpty() || n.isEditable()) b.append(n.isEditable()?"[field] ":"").append(x).append(" | ");
        }
        log(b.toString());
    }
    static AccessibilityNodeInfo match(List<AccessibilityNodeInfo> all, String label) {
        for (var n:all)
            if (value(n.getText()).trim().equalsIgnoreCase(label) || value(n.getContentDescription()).trim().equalsIgnoreCase(label)) return n;
        return null;
    }
    static void click(AccessibilityNodeInfo n) {
        String label=text(n);
        while(n!=null) {
            if(n.isClickable() && n.performAction(AccessibilityNodeInfo.ACTION_CLICK)) { waitMs(540);return; }
            n=n.getParent();
        }
        throw new IllegalStateException("No click action for "+label);
    }
    AccessibilityNodeInfo find(String label) {
        for(int i=0;i<8;i++) {
            var hit=match(nodes(),label);
            if(hit!=null) return hit;
            waitMs(350);
        }
        throw new IllegalStateException("Could not find "+label);
    }
    void openForm() {
        for(int i=0;i<22;i++) {
            var all=nodes();
            if (match(all,"From repo")!=null || all.stream().anyMatch(n->text(n).contains("Repo URL"))) return;
            boolean done=false;
            for(String x:List.of("Don’t allow","Don't allow","Let's go","Let’s go","Got it","Got it!","Not now","Maybe later","Later","Skip","Dismiss","Close","Submit app")) {
                var n=match(all,x);
                if(n!=null) { log("Opening: "+x); click(n);waitMs(1550); done=true;break;}
            }
            if (!done) {
                if(i%4==0) dump();
                if(i>1 && !all.isEmpty() && value(all.get(0).getPackageName()).equals("com.orion.store")) {
                    var n=match(all,"Android");
                    if(n!=null) click(n);
                    else if(text(all.get(0)).contains("Dialog")) sendKeyDownUpSync(KeyEvent.KEYCODE_BACK);
                }
                waitMs(700);
            }
        }
        throw new IllegalStateException("Could not open form");
    }
    List<AccessibilityNodeInfo> inputs() {
        List<AccessibilityNodeInfo> result = new ArrayList<>();
        for(var n:nodes()) if (n.isEnabled() &&
                n.getActionList().contains(AccessibilityNodeInfo.AccessibilityAction.ACTION_SET_TEXT)) result.add(n);
        result.sort(Comparator.comparingInt(n->{Rect r=new Rect(); n.getBoundsInScreen(r);return r.top;}));
        return result;
    }
    void set(int index, String str) {
        var fields=inputs();
        if (fields.size()!=7) {
            for (var field : fields) log("Input "+text(field));
            throw new IllegalStateException("Number of writable fields "+fields.size());
        }
        var node=fields.get(index);
        Bundle b=new Bundle();
        b.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE,str);
        if(!node.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT,b)) throw new IllegalStateException("Could not fill "+index);
        waitMs(490);
    }
    void shot() throws Exception {
        var bitmap=ui.takeScreenshot();
        try (var file=getContext().openFileOutput("form.png",0)) {bitmap.compress(Bitmap.CompressFormat.PNG,100,file);}
    }
    void fill() throws Exception {
        openForm(); waitMs(1000);
        dump();
        set(0,app.getString("repoUrl")); waitMs(9500);
        set(1,app.getString("name"));
        set(2,app.getString("author"));
        set(3,app.getString("description"));
        set(4,app.getString("icon"));
        set(5,app.getString("packageName"));
    }
    void submit() throws Exception {
        var category=app.getString("category");
        dump();
        if(nodes().stream().noneMatch(n->text(n).contains(category))) {
            var cat=nodes().stream().filter(n->text(n).contains("Category *")).findFirst().orElseThrow();
            click(cat);click(find(category));
        }
        for (int i=0;i<10;i++) {
            var existing=nodes().stream().filter(n->text(n).startsWith("Remove screenshot")).findFirst().orElse(null);
            if(existing==null)break;
            click(existing);
        }
        var shots=app.getJSONArray("screenshots");
        for(int i=0;i<shots.length();i++) {
            set(6,shots.getString(i));
            click(find("Add screenshot"));
        }
        waitMs(750); shot();
        click(find("Generate GitHub issue"));
        find("Open GitHub Issue");
        log("Official form complete");
        click(find("Open GitHub Issue"));waitMs(1900);
        if (match(nodes(),"Orion form preview")!=null) {
            click(find("Orion form preview"));waitMs(600);
            if(match(nodes(),"Just once")!=null) click(find("Just once"));
        }
        waitMs(1000);
    }
    public void onStart() {
        Bundle b=new Bundle();
        try {
            ui=getUiAutomation();
            try (var stream=getContext().getAssets().open("app.json")) {
                app=new JSONObject(new String(stream.readAllBytes(),StandardCharsets.UTF_8));
            }
            fill();submit();
            b.putString("result","Complete");finish(0,b);
        } catch(Throwable t) {
            try {dump();shot();}catch(Exception ignored){}
            b.putString("error",android.util.Log.getStackTraceString(t));finish(1,b);
        }
    }
}
