package iq.mustamsakati.rebuild;

import android.content.*;
import android.graphics.*;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.net.Uri;
import android.os.*;
import android.print.*;
import android.provider.MediaStore;
import android.view.WindowManager;
import io.flutter.embedding.android.FlutterActivity;
import io.flutter.embedding.engine.FlutterEngine;
import io.flutter.plugin.common.MethodCall;
import io.flutter.plugin.common.MethodChannel;
import java.io.*;
import java.nio.file.Files;
import java.util.*;
import java.util.concurrent.*;

/** Only Android services live here. Navigation, editing state and UI are in Dart. */
public final class MainActivity extends FlutterActivity {
    static final int CAMERA = 401, GALLERY = 402, EXPORT = 403, RESTORE = 404;
    private final ExecutorService io = Executors.newSingleThreadExecutor();
    private MethodChannel.Result pending;
    private File cameraOutput, export;
    private DocumentServices services;
    private boolean multi;
    private CancellationSignal auth;
    private SharedPreferences prefs() { return getSharedPreferences("MainActivity", MODE_PRIVATE); }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        secure(prefs().getBoolean("secure_screen",true));
    }
    private void secure(boolean on) {
        int flag = WindowManager.LayoutParams.FLAG_SECURE;
        getWindow().setFlags(on ? flag : 0, flag);
    }
    @Override public void configureFlutterEngine(FlutterEngine engine) {
        super.configureFlutterEngine(engine);
        services = new DocumentServices(getApplicationContext());
        io.execute(services::prune);
        new MethodChannel(engine.getDartExecutor().getBinaryMessenger(),"iq.mustamsakati/mobile")
                .setMethodCallHandler(this::handle);
    }

    private void handle(MethodCall call, MethodChannel.Result reply) {
        try {
            switch (call.method) {
                case "settings" -> reply.success(Map.of("icon", LauncherIcon.selected(this),
                        "options",prefs().getString("flutter_options","{}"),
                        "font",AppTypography.family(this).name(),"size",AppTypography.size(this),
                        "english",UiLanguage.isEnglish(this),
                        "secure",prefs().getBoolean("secure_screen",true),
                        "lock",prefs().getBoolean("app_lock",false)));
                case "icon" -> {
                    LauncherIcon.apply(this,call.argument("icon"));
                    reply.success(LauncherIcon.selected(this));
                }
                case "preferences" -> {
                    boolean protect = call.argument("secure");
                    secure(protect);
                    prefs().edit().putString("flutter_options",call.argument("options"))
                            .putString("language",Boolean.TRUE.equals(call.argument("english"))?"en":"ar")
                            .putString("font_family",call.argument("font")).putInt("font_size",call.argument("size"))
                            .putBoolean("secure_screen",protect).putBoolean("app_lock",call.argument("lock")).apply();
                    reply.success(null);
                }
                case "auth" -> authenticate(reply);
                case "camera", "gallery", "restore", "export" -> {
                    if (pending!=null) { reply.error("busy", null, null); return; }
                    pending=reply;
                    multi=Boolean.TRUE.equals(call.argument("multi"));
                    switch (call.method) {
                        case "camera" -> {
                            cameraOutput=services.capture();
                            boolean card=call.argument("card");
                            startActivityForResult(new Intent(this,CameraCaptureActivity.class)
                                .putExtra(CameraCaptureActivity.OUTPUT,cameraOutput.getName())
                                .putExtra(CameraCaptureActivity.CARD,card)
                                .putExtra(CameraCaptureActivity.TITLE,(String)call.argument("title"))
                                .putExtra(CameraCaptureActivity.ACCENT,((Number)call.argument("accent")).intValue())
                                .putExtra(CameraCaptureActivity.ASPECT,card ? 85.60f/53.98f:210f/297f),CAMERA);
                        }
                        case "gallery" -> gallery();
                        case "restore" -> startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
                                .addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"),RESTORE);
                        case "export" -> {
                            export=services.exportable(call.argument("path"));
                            startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT)
                                .addCategory(Intent.CATEGORY_OPENABLE).setType(export.getName().endsWith(".pdf")
                                    ? "application/pdf":"application/octet-stream")
                                .putExtra(Intent.EXTRA_TITLE,(String)call.argument("name")),EXPORT);
                        }
                    }
                }
                case "print" -> {
                    PrintManager manager=getSystemService(PrintManager.class);
                    String title=call.argument("title");
                    String size=call.argument("format");
                    PrintAttributes.MediaSize paper="A5".equals(size)?PrintAttributes.MediaSize.ISO_A5:
                            "Letter".equals(size)?PrintAttributes.MediaSize.NA_LETTER:PrintAttributes.MediaSize.ISO_A4;
                    manager.print(title,new PdfPrintAdapter(services.exportable(call.argument("path")),title,call.argument("count")),
                        new PrintAttributes.Builder().setMediaSize(Boolean.TRUE.equals(call.argument("landscape"))
                            ?paper.asLandscape():paper).setMinMargins(PrintAttributes.Margins.NO_MARGINS).build());
                    reply.success(true);
                }
                default -> job(reply,()->services.call(call));
            }
        } catch (Exception failure) {
            if (pending==reply) pending=null;
            reply.error("android",failure.getClass().getSimpleName(),null);
        }
    }

    private void gallery() {
        if (Build.VERSION.SDK_INT >= 33) {
            Intent intent=new Intent(MediaStore.ACTION_PICK_IMAGES).setType("image/*");
            if(multi) intent.putExtra(MediaStore.EXTRA_PICK_IMAGES_MAX,Math.min(MediaStore.getPickImagesMaxLimit(),20));
            try { startActivityForResult(intent,GALLERY); return; } catch(ActivityNotFoundException ignored) {}
        }
        startActivityForResult(new Intent(Intent.ACTION_PICK)
                .setDataAndType(MediaStore.Images.Media.EXTERNAL_CONTENT_URI,"image/*")
                .putExtra(Intent.EXTRA_ALLOW_MULTIPLE,multi),GALLERY);
    }

    @Override protected void onActivityResult(int request,int code,Intent data) {
        super.onActivityResult(request,code,data);
        if(request<CAMERA || request>RESTORE || pending==null) return;
        MethodChannel.Result reply=pending;
        pending=null;
        if(request==CAMERA && code==CameraCaptureActivity.CHOOSE_GALLERY) {
            cameraOutput.delete();
            try { pending=reply; gallery(); } catch(Exception failure){pending=null; reply.error("gallery",null,null);}
            return;
        }
        if(code!=RESULT_OK) {
            if(request==CAMERA && cameraOutput!=null) cameraOutput.delete();
            reply.success(null); return;
        }
        File output=export,photo=cameraOutput;
        job(reply,()->{
            if(request==CAMERA) {
                if(photo==null || photo.length()==0) throw new IOException();
                return List.of(photo.getPath());
            }
            if(data==null) throw new IOException();
            if(request==EXPORT) {
                try(OutputStream out=getContentResolver().openOutputStream(data.getData(),"wt")) {
                    Files.copy(output.toPath(),out);
                }
                return true;
            }
            if(request==RESTORE) { services.restoreUri=data.getData(); return true; }
            List<String> paths=new ArrayList<>();
            ClipData clips=data.getClipData();
            int count=clips==null?1:Math.min(20,clips.getItemCount());
            for(int i=0;i<count;i++) {
                Uri uri=clips==null?data.getData():clips.getItemAt(i).getUri();
                if(uri==null || !"content".equals(uri.getScheme())) throw new IOException();
                File dest=services.capture();
                try(InputStream in=getContentResolver().openInputStream(uri);
                    OutputStream out=new FileOutputStream(dest)) {
                    byte[] buffer=new byte[65536];
                    long bytes=0;
                    for(int n;(n=in.read(buffer))!=-1;) {
                        if((bytes+=n)>80*1024*1024) throw new IOException();
                        out.write(buffer,0,n);
                    }
                } catch(Exception e) { dest.delete(); throw e; }
                paths.add(dest.getPath());
            }
            return paths;
        });
    }
    private void job(MethodChannel.Result reply,Callable<Object> task) {
        io.execute(()->{
            try {
                Object value=task.call();
                runOnUiThread(()->{if(!isDestroyed()) reply.success(value);});
            } catch(Exception | OutOfMemoryError error) {
                runOnUiThread(()->{if(!isDestroyed()) reply.error("operation",error.getClass().getSimpleName(),null);});
            }
        });
    }
    private void authenticate(MethodChannel.Result reply) {
        int allowed=BiometricManager.Authenticators.BIOMETRIC_STRONG | BiometricManager.Authenticators.DEVICE_CREDENTIAL;
        if(getSystemService(BiometricManager.class).canAuthenticate(allowed)!=BiometricManager.BIOMETRIC_SUCCESS){
            reply.success(false);return;
        }
        if(auth!=null)auth.cancel();
        auth=new CancellationSignal();
        new BiometricPrompt.Builder(this).setTitle(UiLanguage.text(this,"فتح مستمسكاتي"))
            .setAllowedAuthenticators(allowed).build().authenticate(auth,getMainExecutor(),new BiometricPrompt.AuthenticationCallback(){
                @Override public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult r){reply.success(true);}
                @Override public void onAuthenticationError(int code,CharSequence reason){reply.success(false);}
            });
    }
    @Override protected void onDestroy(){
        if(auth!=null)auth.cancel();
        if(services!=null)io.execute(services::close);
        io.shutdown();
        super.onDestroy();
    }
}
