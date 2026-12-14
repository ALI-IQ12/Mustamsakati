package demo.orion.form;

import android.app.Activity;
import android.os.Bundle;
import android.widget.TextView;
import java.nio.charset.StandardCharsets;

// This empty test VM has no user account. Show only the public submission URI
// opened by the store. This test app has no network permission.
public final class Preview extends Activity {
    public void onCreate(Bundle state) {
        super.onCreate(state);
        var uri = getIntent().getData();
        if (uri == null || !"github.com".equals(uri.getHost()) ||
            !"/RookieEnough/Orion-Data/issues/new".equals(uri.getPath()) ||
            !uri.getQueryParameter("body").contains("iq.mustamsakati.rebuild")) { finish(); return; }
        try (var out = openFileOutput("request.txt", MODE_PRIVATE)) {
            out.write(uri.toString().getBytes(StandardCharsets.UTF_8));
        } catch (Exception e) { throw new RuntimeException(e); }
        TextView t = new TextView(this);
        t.setText(uri.getQueryParameter("title")+"\n\n"+uri.getQueryParameter("body"));
        setContentView(t);
    }
}
