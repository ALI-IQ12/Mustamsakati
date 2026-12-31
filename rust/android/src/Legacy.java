package iq.mustamsakati.rebuild;
import java.io.*;
import java.util.*;
import java.nio.file.Files;
import org.json.*;

/** Always use the saved (already redacted) revision. Never substitute its private source. */
public final class Legacy {
    public static String read(String from,String stage,String password) throws Exception {
        File root=new File(stage);
        char[] key=password.toCharArray();
        try(BufferedInputStream in=new BufferedInputStream(new FileInputStream(from))){
            in.mark(32);
            boolean locked=BackupArchive.passwordProtected(in);
            in.reset();
            BackupArchive.restore(root,in,locked?key:null);
        }finally{Arrays.fill(key,'\0');}
        return index(root).toString();
    }
    public static String installed(android.content.Context ctx)throws Exception{
        JSONObject data=index(ctx.getFilesDir());
        var settings=ctx.getSharedPreferences("MainActivity",0);
        data.put("device_lock",settings.getBoolean("app_lock",false));
        data.put("secure",settings.getBoolean("secure_screen",true));
        var gate=ctx.getSharedPreferences("archiveGate",0);
        if(gate.contains("hash")){
            String salt=gate.getString("salt",null),hash=gate.getString("hash",null);
            if(Base64.getDecoder().decode(salt).length!=16 || Base64.getDecoder().decode(hash).length!=32)
                throw new IOException("Bad archive gate");
            data.put("gate","v4:"+salt+":"+hash);
        }
        return data.toString();
    }
    // Preserve the verifier used by v4 DocumentServices.archivePass on existing installations.
    public static boolean verify(String gate,String supplied)throws Exception{
        String[] stored=gate.split(":",-1);
        if(stored.length!=3||!stored[0].equals("v4")||supplied.length()<6)return false;
        char[] password=supplied.toCharArray();
        var spec=new javax.crypto.spec.PBEKeySpec(password,Base64.getDecoder().decode(stored[1]),310000,256);
        Arrays.fill(password,'\0');
        try{
            byte[] actual=javax.crypto.SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).getEncoded();
            return java.security.MessageDigest.isEqual(actual,Base64.getDecoder().decode(stored[2]));
        }finally{spec.clearPassword();}
    }
    private static JSONObject index(File root)throws Exception{
        JSONArray docs=new JSONArray(),pdfs=new JSONArray();
        for(String dir:new String[]{"documents","saved-pdfs"}){
            File directory=new File(root,dir);
            if(!directory.exists())continue;
            File[] folders=Objects.requireNonNull(directory.listFiles());
            for(File folder:folders){
                if(!folder.isDirectory()||folder.getName().startsWith("."))continue;
                if(!new File(folder,"document.json").isFile()&&folder.list()!=null&&folder.list().length==0)continue;
                JSONObject meta=new JSONObject(new String(Files.readAllBytes(new File(folder,"document.json").toPath()),java.nio.charset.StandardCharsets.UTF_8));
                JSONObject item=new JSONObject().put("title",meta.getString("title")).put("date",Math.max(0,meta.optLong("date"))).put("folder",folder.getName());
                if(dir.equals("saved-pdfs")){
                    JSONArray members=meta.optJSONArray("members");
                    pdfs.put(item.put("locked",meta.optBoolean("protected")).put("member",members==null?"":members.optString(0)));
                    continue;
                }
                TreeMap<Integer,String> pages=new TreeMap<>();
                for(File file:Objects.requireNonNull(folder.listFiles())){
                    String n=file.getName();
                    if(n.matches("page-[0-9]{3}\\.jpg"))pages.putIfAbsent(PageEdit.slot(file),n);
                    if(n.matches("edit-[0-9]{3}\\.dat")){
                        PageEdit.Revision r=PageEdit.read(file);
                        pages.put(r.slot(),r.image(folder).getName());
                    }
                }
                ArrayList<String> files=new ArrayList<>(pages.values());
                if(files.size()>1 && meta.optBoolean("swapped"))Collections.swap(files,0,1);
                docs.put(item.put("pages",new JSONArray(files)).put("category",meta.optString("category"))
                    .put("member",meta.optString("member")).put("size",new JSONArray().put(meta.optDouble("cardWidth",85.6)).put(meta.optDouble("cardHeight",53.98))));
            }
        }
        return new JSONObject().put("docs",docs).put("pdfs",pdfs);
    }
}
