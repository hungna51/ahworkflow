package vn.oft.ahw;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.hardware.biometrics.BiometricManager.Authenticators;
import android.hardware.biometrics.BiometricPrompt;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.PowerManager;
import android.os.SystemClock;
import android.provider.Settings;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsetsController;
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
import android.widget.Toast;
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
    /** What a press on a notification wants to see, until the page is there. */
    private String wanted = "";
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

    /** The page follows the night by itself; the bars and the cover are told here. */
    @Override
    public void onConfigurationChanged(Configuration now) {
        super.onConfigurationChanged(now);
        boolean light = (now.uiMode & Configuration.UI_MODE_NIGHT_MASK) != Configuration.UI_MODE_NIGHT_YES;
        cover.setBackgroundColor(getColor(R.color.back));
        getWindow().setStatusBarColor(getColor(R.color.surface));
        getWindow().setNavigationBarColor(getColor(R.color.surface));
        int bars = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
        getWindow().getInsetsController().setSystemBarsAppearance(light ? bars : 0, bars);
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
        } else {
            lead();
        }
        if (Build.VERSION.SDK_INT >= 33
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
        }
        NewsService.start(this);
    }

    /** Leads the page to what the notification was about. */
    private void lead() {
        if (wanted.isEmpty() || locked) return;
        web.evaluateJavascript("window.ahwMo && window.ahwMo(" + JSONObject.quote(wanted) + ")", null);
        wanted = "";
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
                case "kho_xac_nhan":
                case "kho_chon":
                case "kho_dien": return new String[] {"Xác nhận dữ liệu của kho", "Các dòng tiếp theo trong 5 phút không hỏi lại."};
                case "kho_nhieu": return new String[] {"Xác nhận " + act.getJSONArray("dong").length() + " dòng dữ liệu của kho", ""};
                case "tu_nhan": return new String[] {act.getBoolean("bat") ? "Bật Tự nhận và gửi đơn" : "Tắt Tự nhận và gửi đơn", ""};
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
            signature = computer.toSign();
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
        String to = intent == null ? null : intent.getStringExtra(NewsService.OPEN);
        if (to != null && !to.isEmpty()) {
            wanted = to;
            intent.removeExtra(NewsService.OPEN);
            if (!locked && computer.owns(Uri.parse(String.valueOf(web.getUrl())))) lead();
        }
        Uri uri = intent == null ? null : intent.getData();
        if (uri == null || uri.isOpaque() || !"ahw".equals(uri.getScheme())) return;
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
                    // The pairing there was still works.
                    boolean back = computer.paired();
                    tell("Chưa ghép được: " + why, back ? "Về màn hình chính" : null, () -> {
                        if (locked) unlock(); else load();
                    });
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
        public void onPageFinished(WebView view, String url) {
            if (computer.owns(Uri.parse(url))) lead();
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

        /** Which kinds are told, as JSON. */
        @JavascriptInterface
        public String bao() {
            return "{\"duyet\":" + NewsService.tells(MainActivity.this, "duyet")
                    + ",\"canh\":" + NewsService.tells(MainActivity.this, "canh")
                    + ",\"xong\":" + NewsService.tells(MainActivity.this, "xong") + "}";
        }

        @JavascriptInterface
        public void datBao(String kind, boolean on) {
            if (kind.matches("duyet|canh|xong")) NewsService.tell(MainActivity.this, kind, on);
        }

        /** Asks Android to let the connection live while the device sleeps. */
        @JavascriptInterface
        public void choBao() {
            runOnUiThread(() -> {
                if (getSystemService(PowerManager.class).isIgnoringBatteryOptimizations(getPackageName())) {
                    Toast.makeText(MainActivity.this, "Đã được phép.", Toast.LENGTH_SHORT).show();
                    return;
                }
                startActivity(new Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS,
                        Uri.parse("package:" + getPackageName())));
            });
        }

        /** The computer does not know this device any more. */
        @JavascriptInterface
        public void roi() {
            runOnUiThread(() -> {
                computer.forget();
                NewsService.stop(MainActivity.this);
                web.loadUrl("about:blank");
                tell("Máy tính đã gỡ máy này. Muốn dùng lại thì ghép lại.", null, null);
            });
        }
    }
}
