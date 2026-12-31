package iq.mustamsakati.rebuild;

import static org.junit.Assert.*;
import java.io.*;
import java.util.UUID;
import java.nio.file.Files;
import org.json.JSONObject;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=34)
public class LegacyTest {
    @Test public void installedArchiveKeepsTheDeviceAndArchiveLocks()throws Exception{
        var context=RuntimeEnvironment.getApplication();
        String pass="sample-archive";
        byte[] salt=new byte[16];
        var spec=new javax.crypto.spec.PBEKeySpec(pass.toCharArray(),salt,310000,256);
        byte[] hash=javax.crypto.SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).getEncoded();
        spec.clearPassword();
        var encoder=java.util.Base64.getEncoder();
        context.getSharedPreferences("archiveGate",0).edit().putString("hash",encoder.encodeToString(hash))
            .putString("salt",encoder.encodeToString(salt)).commit();
        context.getSharedPreferences("MainActivity",0).edit().putBoolean("app_lock",true).commit();
        File dir=new File(context.getFilesDir(),"documents/"+UUID.randomUUID());
        assertTrue(dir.mkdirs());
        Files.write(new File(dir,"document.json").toPath(),"{\"title\":\"two\",\"swapped\":true}".getBytes());
        for(String name:new String[]{"page-001.jpg","page-002.jpg","original-001-secret.img"})
            Files.write(new File(dir,name).toPath(),new byte[]{1,2});
        JSONObject data=new JSONObject(Legacy.installed(context));
        assertTrue(data.getBoolean("device_lock"));
        assertTrue(Legacy.verify(data.getString("gate"),pass));
        assertFalse(Legacy.verify(data.getString("gate"),"other-password"));
        assertFalse(data.toString().contains("secret.img"));
        assertEquals("page-002.jpg",data.getJSONArray("docs").getJSONObject(0).getJSONArray("pages").getString(0));
        assertTrue(new File(dir,"page-001.jpg").exists());
    }
    @Test public void importsEncryptedAndPlainWithSwappedPages() throws Exception {
        File cache=RuntimeEnvironment.getApplication().getCacheDir();
        File base=Files.createTempDirectory(cache.toPath(),"legacy").toFile();
        File doc=new File(base,"documents/"+UUID.randomUUID());
        assertTrue(doc.mkdirs());
        Files.write(new File(doc,"document.json").toPath(),"{\"title\":\"two\",\"swapped\":true}".getBytes());
        Files.write(new File(doc,"page-001.jpg").toPath(),new byte[]{1,2});
        Files.write(new File(doc,"page-002.jpg").toPath(),new byte[]{3,4});
        for(String pass:new String[]{"","backup-demo-only"}){
            File store=File.createTempFile("backup","zip",cache);
            try(FileOutputStream out=new FileOutputStream(store)){
                BackupArchive.create(base,out,pass.isEmpty()?null:pass.toCharArray(),"{}".getBytes());
            }
            File dst=Files.createTempDirectory(cache.toPath(),"read").toFile();
            String result=Legacy.read(store.getPath(),dst.getPath(),pass);
            assertEquals("page-002.jpg",new JSONObject(result).getJSONArray("docs").getJSONObject(0).getJSONArray("pages").getString(0));
        }
    }
}
