package vn.oft.ahw;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;
import android.os.Build;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.math.BigInteger;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyPairGenerator;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.Signature;
import java.security.interfaces.ECPublicKey;
import java.security.spec.ECGenParameterSpec;
import java.util.UUID;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.json.JSONException;
import org.json.JSONObject;

/** The computer this device is paired with, and the two keys: one to talk, one the finger opens. */
final class Computer {
    private static final String STORE = "AndroidKeyStore";
    private static final String ALIAS = "ahw-van-tay-";
    private static final Pattern ADDRESS =
            Pattern.compile("100\\.(\\d{1,3})\\.\\d{1,3}\\.\\d{1,3}:\\d{1,5}");

    private final SharedPreferences kept;

    Computer(Context context) {
        kept = context.getSharedPreferences("may", Context.MODE_PRIVATE);
    }

    /** "100.x.y.z:port", or "" before pairing. */
    String address() {
        return kept.getString("dia", "");
    }

    String key() {
        return kept.getString("khoa", "");
    }

    boolean paired() {
        return !address().isEmpty() && !key().isEmpty();
    }

    void forget() {
        drop(alias());
        kept.edit().clear().apply();
    }

    /** The name of the key the finger opens for this pairing. */
    private String alias() {
        return kept.getString("ten-khoa", "");
    }

    private static void drop(String alias) {
        try {
            if (!alias.isEmpty()) store().deleteEntry(alias);
        } catch (GeneralSecurityException | IOException e) {
            // A key nobody knows the public half of opens nothing.
        }
    }

    /** Only addresses of a tailnet, 100.64.0.0/10: nothing else is encrypted on the way. */
    static boolean inTailnet(String address) {
        Matcher m = ADDRESS.matcher(address);
        if (!m.matches()) return false;
        int second = Integer.parseInt(m.group(1));
        return second >= 64 && second < 128;
    }

    /** Whether the page may be at this address. */
    boolean owns(Uri uri) {
        return paired() && "http".equals(uri.getScheme()) && address().equals(uri.getEncodedAuthority());
    }

    private static KeyStore store() throws GeneralSecurityException, IOException {
        KeyStore s = KeyStore.getInstance(STORE);
        s.load(null);
        return s;
    }

    /** Makes the key the finger opens. It fails on a device without a screen lock. */
    private static String newPoint(String alias) throws GeneralSecurityException, IOException {
        KeyPairGenerator g = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, STORE);
        g.initialize(new KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_SIGN)
                .setAlgorithmParameterSpec(new ECGenParameterSpec("secp256r1"))
                .setDigests(KeyProperties.DIGEST_SHA256)
                .setUserAuthenticationRequired(true)
                .setUserAuthenticationParameters(0,
                        KeyProperties.AUTH_BIOMETRIC_STRONG | KeyProperties.AUTH_DEVICE_CREDENTIAL)
                .setInvalidatedByBiometricEnrollment(false)
                .build());
        ECPublicKey p = (ECPublicKey) g.generateKeyPair().getPublic();
        return "04" + half(p.getW().getAffineX()) + half(p.getW().getAffineY());
    }

    private static String half(BigInteger n) {
        return String.format("%064x", n);
    }

    /** A signature that waits for the finger. */
    Signature toSign() throws GeneralSecurityException, IOException {
        Signature s = Signature.getInstance("SHA256withECDSA");
        PrivateKey key = (PrivateKey) store().getKey(alias(), null);
        if (key == null) throw new GeneralSecurityException("no key");
        s.initSign(key);
        return s;
    }

    static String hex(byte[] bytes) {
        StringBuilder out = new StringBuilder();
        for (byte b : bytes) out.append(String.format("%02x", b));
        return out.toString();
    }

    /** Pairs with the code read from the computer; not on the main thread. */
    void pair(String address, String code) throws IOException {
        if (!inTailnet(address)) throw new IOException("Địa chỉ này không thuộc mạng Tailscale.");
        // The key of the pairing there is stays until the new one is taken.
        String alias = ALIAS + UUID.randomUUID();
        String old = alias();
        String point;
        try {
            point = newPoint(alias);
        } catch (GeneralSecurityException | RuntimeException e) {
            throw new IOException("Cần đặt khóa màn hình cho máy này (mã PIN, hình vẽ hoặc vân tay), rồi ghép lại.");
        }
        try {
            JSONObject ask = new JSONObject();
            ask.put("ma", code);
            ask.put("ten", Build.MANUFACTURER + " " + Build.MODEL);
            ask.put("khoa", point);
            JSONObject said = post(address, "/api/ghep", null, ask.toString(), 15000);
            kept.edit().putString("dia", address).putString("khoa", said.getString("khoa")).putString("ten-khoa", alias).commit();
            drop(old);
        } catch (IOException e) {
            drop(alias);
            throw e;
        } catch (JSONException e) {
            drop(alias);
            throw new IOException("Máy tính trả lời không đúng dạng.");
        }
    }

    static JSONObject post(String address, String path, String key, String body, int wait) throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL("http://" + address + path).openConnection();
        try {
            c.setConnectTimeout(10000);
            c.setReadTimeout(wait);
            c.setInstanceFollowRedirects(false);
            c.setDoOutput(true);
            c.setRequestMethod("POST");
            if (key != null) c.setRequestProperty("Authorization", "Bearer " + key);
            c.getOutputStream().write(body.getBytes(StandardCharsets.UTF_8));
            int status = c.getResponseCode();
            InputStream in = status < 400 ? c.getInputStream() : c.getErrorStream();
            ByteArrayOutputStream all = new ByteArrayOutputStream();
            byte[] part = new byte[8192];
            for (int n; in != null && (n = in.read(part)) > 0; ) all.write(part, 0, n);
            JSONObject said;
            try {
                said = new JSONObject(all.toString("UTF-8"));
            } catch (JSONException e) {
                throw new IOException("Máy tính trả lời không đúng dạng.");
            }
            if (status != 200) throw new Refused(status, said.optString("loi", "Máy tính từ chối."));
            return said;
        } finally {
            c.disconnect();
        }
    }

    static final class Refused extends IOException {
        final int status;

        Refused(int status, String words) {
            super(words);
            this.status = status;
        }
    }
}
