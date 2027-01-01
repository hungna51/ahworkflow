package vn.oft.ahw;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.hardware.biometrics.BiometricManager.Authenticators;
import android.hardware.biometrics.BiometricPrompt;
import android.net.Uri;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.SystemClock;
import android.view.Gravity;
import android.view.View;
import android.webkit.JavascriptInterface;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.security.Signature;
import org.json.JSONException;
import org.json.JSONObject;

/** Shows the page of the paired computer, keeps the keys, and asks for the finger. */
public final class MainActivity extends Activity {
    /** Away longer than this, the app asks who is there. */
    private static final long LOCK_AFTER = 5 * 60 * 1000;
    private static final int WHO = Authenticators.BIOMETRIC_STRONG | Authenticators.DEVICE_CREDENTIAL;

    private Computer computer;
    private WebView web;
    private LinearLayout cover;
    private TextView words;
    private Button again;
    private boolean locked = true;
    private boolean asking;
    private long left;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        computer = new Computer(this);
        FrameLayout root = new FrameLayout(this);
        root.setFitsSystemWindows(true);
        web = new WebView(this);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setCacheMode(WebSettings.LOAD_NO_CACHE);
        s.setSaveFormData(false);
        web.setWebViewClient(new Page());
        web.addJavascriptInterface(new Bridge(), "AHW");
        root.addView(web);

        int pad = (int) (24 * getResources().getDisplayMetrics().density);
        cover = new LinearLayout(this);
        cover.setOrientation(LinearLayout.VERTICAL);
        cover.setGravity(Gravity.CENTER);
        cover.setPadding(pad, pad, pad, pad);
        android.util.TypedValue back = new android.util.TypedValue();
        getTheme().resolveAttribute(android.R.attr.colorBackground, back, true);
        cover.setBackgroundColor(back.data);
        cover.setClickable(true);
        words = new TextView(this);
        words.setTextSize(16);
        words.setGravity(Gravity.CENTER);
        words.setPadding(0, 0, 0, pad);
        again = new Button(this);
        cover.addView(words);
        cover.addView(again);
        root.addView(cover);
        setContentView(root);
        take(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        take(intent);
    }

    @Override
    protected void onPause() {
        super.onPause();
        web.onPause();
        left = SystemClock.elapsedRealtime();
    }

    @Override
    protected void onResume() {
        super.onResume();
        web.onResume();
        if (!locked && SystemClock.elapsedRealtime() - left > LOCK_AFTER) locked = true;
        if (!computer.paired()) {
            tell("Chưa ghép với máy tính.\n\nTrên máy tính mở AHWorkflow, vào Cài đặt, trang Điện thoại, bấm Ghép điện thoại rồi quét mã bằng camera của máy này.", null, null);
        } else if (locked) {
            unlock();
        }
    }

    @Override
    public void onBackPressed() {
        web.evaluateJavascript("!!(window.ahwLui && window.ahwLui())", used -> {
            if (!"true".equals(used)) moveTaskToBack(true);
        });
    }

    private void tell(String text, String press, Runnable go) {
        words.setText(text);
        again.setVisibility(press == null ? View.GONE : View.VISIBLE);
        if (press != null) {
            again.setText(press);
            again.setOnClickListener(v -> go.run());
        }
        cover.setVisibility(View.VISIBLE);
    }

    private void load() {
        cover.setVisibility(View.GONE);
        if (web.getUrl() == null || !computer.owns(Uri.parse(web.getUrl()))) {
            web.loadUrl("http://" + computer.address() + "/");
        }
    }

    // ---- Who is there

    private void unlock() {
        tell("AHWorkflow đang khóa.", "Mở khóa", this::unlock);
        if (asking) return;
        prompt("Mở AHWorkflow", "", null, result -> {
            locked = false;
            load();
        }, () -> { });
    }

    private interface Done {
        void with(BiometricPrompt.AuthenticationResult result);
    }

    private void prompt(String title, String more, Signature signature, Done done, Runnable no) {
        asking = true;
        BiometricPrompt.Builder b = new BiometricPrompt.Builder(this)
                .setTitle(title).setAllowedAuthenticators(WHO).setConfirmationRequired(true);
        if (!more.isEmpty()) b.setDescription(more);
        BiometricPrompt.AuthenticationCallback said = new BiometricPrompt.AuthenticationCallback() {
            @Override
            public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult result) {
                asking = false;
                done.with(result);
            }

            @Override
            public void onAuthenticationError(int code, CharSequence why) {
                asking = false;
                no.run();
            }
        };
        if (signature == null) {
            b.build().authenticate(new CancellationSignal(), getMainExecutor(), said);
        } else {
            b.build().authenticate(new BiometricPrompt.CryptoObject(signature), new CancellationSignal(), getMainExecutor(), said);
        }
    }

    /** What the finger agrees to, read from the very text that is signed. */
    private static String[] meaning(String text) {
        try {
            JSONObject act = new JSONObject(text.substring(text.indexOf('\n') + 1));
            switch (act.getString("viec")) {
                case "gui": return new String[] {"Gửi lên Teams", "Tin và tệp trên thẻ vừa bấm sẽ được gửi."};
                case "cho_phep": return new String[] {"Cho phép AI làm việc này", ""};
                case "hoi_phu_trach": return new String[] {"Gửi câu hỏi lên Teams", "Câu hỏi được chuyển cho người phụ trách."};
                case "lam_don": return new String[] {"Làm đơn " + act.getString("ma"), "AI mở một phiên mới."};
                case "chay": return new String[] {"Chạy quy trình", "AI mở một phiên mới."};
                default: return null;
            }
        } catch (JSONException e) {
            return null;
        }
    }

    private void sign(int n, String text) {
        String[] what = meaning(text);
        if (locked || asking || what == null) {
            answer(n, "");
            return;
        }
        Signature signature;
        try {
            signature = Computer.toSign();
        } catch (Exception e) {
            computer.forget();
            tell("Khóa vân tay của máy này không còn dùng được, có thể vì khóa màn hình đã đổi. Ghép lại với máy tính.", null, null);
            return;
        }
        prompt(what[0], what[1], signature, result -> {
            try {
                Signature open = result.getCryptoObject().getSignature();
                open.update(text.getBytes(StandardCharsets.UTF_8));
                answer(n, Computer.hex(open.sign()));
            } catch (Exception e) {
                answer(n, "");
            }
        }, () -> answer(n, ""));
    }

    private void answer(int n, String hex) {
        web.evaluateJavascript("window.ahwKy(" + n + ",'" + hex + "')", null);
    }

    // ---- Pairing

    private void take(Intent intent) {
        Uri uri = intent == null ? null : intent.getData();
        if (uri == null || !"ahw".equals(uri.getScheme())) return;
        intent.setData(null);
        String address = uri.getQueryParameter("dia");
        String code = uri.getQueryParameter("ma");
        if (address == null || code == null || !code.matches("[0-9a-f]{64}") || !Computer.inTailnet(address)) {
            new AlertDialog.Builder(this).setMessage("Mã ghép không đúng. Tạo mã mới trên máy tính.").setPositiveButton("Đóng", null).show();
            return;
        }
        // Another app or a web page can open this address too, so the user agrees first.
        new AlertDialog.Builder(this)
                .setTitle("Ghép với máy tính này?")
                .setMessage(address + "\n\nĐịa chỉ này phải giống địa chỉ trên trang Điện thoại của AHWorkflow.")
                .setNegativeButton("Không", null)
                .setPositiveButton("Ghép", (d, w) -> pair(address, code))
                .show();
    }

    private void pair(String address, String code) {
        tell("Đang ghép", null, null);
        new Thread(() -> {
            String bad = null;
            try {
                computer.pair(address, code);
            } catch (IOException e) {
                bad = e.getMessage() == null ? "Không nối được máy tính." : e.getMessage();
            }
            String why = bad;
            runOnUiThread(() -> {
                if (why == null) {
                    locked = true;
                    unlock();
                } else {
                    tell("Chưa ghép được: " + why, null, null);
                }
            });
        }).start();
    }

    // ---- The page

    private final class Page extends WebViewClient {
        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            return !computer.owns(request.getUrl());
        }

        @Override
        public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
            if (request.isForMainFrame()) {
                view.loadUrl("about:blank");
                tell("Không nối được máy tính.\n\nKiểm Tailscale đang bật trên máy này, máy tính đang bật và AHWorkflow đang chạy.", "Thử lại", MainActivity.this::load);
            }
        }
    }

    /** What the page may ask of the app. */
    private final class Bridge {
        @JavascriptInterface
        public String khoa() {
            return computer.key();
        }

        @JavascriptInterface
        public void ky(int n, String text) {
            runOnUiThread(() -> sign(n, text));
        }

        /** The computer does not know this device any more. */
        @JavascriptInterface
        public void roi() {
            runOnUiThread(() -> {
                computer.forget();
                web.loadUrl("about:blank");
                tell("Máy tính đã gỡ máy này. Muốn dùng lại thì ghép lại.", null, null);
            });
        }
    }
}
