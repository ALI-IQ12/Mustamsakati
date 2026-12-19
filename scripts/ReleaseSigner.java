import com.android.apksig.ApkSigner;
import com.android.apksig.KeyConfig;
import com.android.apksig.SignerEngine;
import com.android.apksig.kms.KmsSignerEngineProvider;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.Signature;
import java.security.SignatureException;
import java.security.cert.CertificateFactory;
import java.security.cert.X509Certificate;
import java.security.spec.AlgorithmParameterSpec;
import java.util.Base64;
import java.util.List;

// The Android SDK generates the APK v2 request and assembles the final APK.
// This optional detached path uses only the certificate and an external signature.
public final class ReleaseSigner implements KmsSignerEngineProvider {
    private static final class RequestReady extends RuntimeException {}
    private static Path request;
    private static X509Certificate certificate;
    private static boolean preparing;

    public String getKmsType() { return "detached"; }

    public SignerEngine getInstance(KeyConfig.Kms key, String algorithm, AlgorithmParameterSpec params) {
        if (!"SHA256withRSA".equalsIgnoreCase(algorithm) || params != null)
            throw new IllegalArgumentException("Unexpected signing algorithm " + algorithm);
        return payload -> {
            try {
                if (preparing) {
                    Files.write(request, payload);
                    throw new RequestReady();
                }
                if (!java.util.Arrays.equals(payload, Files.readAllBytes(request)))
                    throw new SignatureException("APK does not match the approved request");
                byte[] signature = Base64.getDecoder().decode(System.getenv("APK_SIGNATURE"));
                Signature verifier = Signature.getInstance(algorithm);
                verifier.initVerify(certificate.getPublicKey());
                verifier.update(payload);
                if (!verifier.verify(signature)) throw new SignatureException("Release signature invalid");
                return signature;
            } catch (IOException error) {
                throw new SignatureException(error);
            }
        };
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 4 || !(args[0].equals("request") || args[0].equals("apply")))
            throw new IllegalArgumentException("request|apply input.apk request.bin output.apk");
        preparing = args[0].equals("request");
        request = Path.of(args[2]);
        try (var stream = Files.newInputStream(Path.of("releases/android-release.crt"))) {
            certificate = (X509Certificate) CertificateFactory.getInstance("X.509").generateCertificate(stream);
        }
        certificate.checkValidity();
        var key = new KeyConfig.Kms("detached", "mustamsakati");
        var signer = new ApkSigner.SignerConfig.Builder("mustamsakati", key, List.of(certificate)).build();
        try {
            // Android 12L+ supports v2. Exactly one external signature is required.
            new ApkSigner.Builder(List.of(signer))
                .setInputApk(new File(args[1])).setOutputApk(new File(args[3]))
                .setV1SigningEnabled(false).setV2SigningEnabled(true)
                .setV3SigningEnabled(false).setV4SigningEnabled(false)
                .setAlignmentPreserved(true).setDebuggableApkPermitted(false)
                .setOtherSignersSignaturesPreserved(false).build().sign();
            if (preparing) throw new IllegalStateException("Missing signing request");
        } catch (Exception error) {
            for (Throwable t = error; t != null; t = t.getCause()) {
                if (preparing && t instanceof RequestReady) {
                    Files.deleteIfExists(Path.of(args[3]));
                    return;
                }
            }
            throw error;
        }
    }
}
