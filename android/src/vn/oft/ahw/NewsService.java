package vn.oft.ahw;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;
import java.io.IOException;
import java.util.HashSet;
import java.util.Set;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Stays connected to the computer and shows what waits there. The words are codes and kinds only, so
 * they may stand on a locked screen.
 */
public final class NewsService extends Service {
    static final String OPEN = "mo";
    private static final String STAY = "noi";
    private static final String NEWS = "viec";
    private static final int STAY_ID = 1;
    /** The computer answers within 50 seconds even when nothing is new. */
    private static final int WAIT = 70000;

    private volatile Thread runs;

    static void start(Context context) {
        if (new Computer(context).paired()) {
            context.startForegroundService(new Intent(context, NewsService.class));
        }
    }

    static void stop(Context context) {
        context.stopService(new Intent(context, NewsService.class));
        context.getSystemService(NotificationManager.class).cancelAll();
        kept(context).edit().remove("co").apply();
    }

    /** Android took the notifications away: what still waits is told again. */
    static void again(Context context) {
        kept(context).edit().remove("co").commit();
        start(context);
    }

    private static SharedPreferences kept(Context context) {
        return context.getSharedPreferences("bao", Context.MODE_PRIVATE);
    }

    /** Whether this kind is told: "duyet", "canh", "xong". */
    static boolean tells(Context context, String kind) {
        return kept(context).getBoolean(kind, !"xong".equals(kind));
    }

    static void tell(Context context, String kind, boolean on) {
        kept(context).edit().putBoolean(kind, on).apply();
    }

    @Override
    public void onCreate() {
        super.onCreate();
        NotificationManager m = getSystemService(NotificationManager.class);
        NotificationChannel stay = new NotificationChannel(STAY, "Giữ kết nối", NotificationManager.IMPORTANCE_MIN);
        stay.setShowBadge(false);
        m.createNotificationChannel(stay);
        m.createNotificationChannel(new NotificationChannel(NEWS, "Việc chờ bạn", NotificationManager.IMPORTANCE_HIGH));
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        show("AHWorkflow đang nối");
        if (runs == null) {
            runs = new Thread(this::run, "news");
            runs.start();
        }
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        Thread t = runs;
        runs = null;
        if (t != null) t.interrupt();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private void show(String words) {
        Notification n = new Notification.Builder(this, STAY)
                .setSmallIcon(R.drawable.sign).setContentTitle(words).setOngoing(true).setGroup(STAY)
                .setContentIntent(open("", 0)).build();
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(STAY_ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
        } else {
            startForeground(STAY_ID, n);
        }
    }

    private PendingIntent open(String to, int code) {
        Intent i = new Intent(this, MainActivity.class).putExtra(OPEN, to)
                .setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        return PendingIntent.getActivity(this, code, i, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    private void run() {
        Computer computer = new Computer(this);
        String had = null;
        long pause = 5000;
        boolean lost = false;
        while (runs == Thread.currentThread() && computer.paired()) {
            try {
                JSONObject ask = new JSONObject();
                if (had != null) ask.put("v", had);
                JSONObject said = Computer.post(computer.address(), "/api/tin", computer.key(), ask.toString(), WAIT);
                if (lost) show("AHWorkflow đang nối");
                lost = false;
                pause = 5000;
                had = said.getString("v");
                if (!said.optBoolean("nguyen")) put(said.getJSONArray("tin"));
            } catch (Computer.Refused e) {
                if (e.status == 401) {
                    // Removed on the computer: the app itself says so when it is opened.
                    stopSelf();
                    return;
                }
                pause = rest(pause);
            } catch (IOException | JSONException e) {
                if (!lost) show("Không nối được máy tính");
                lost = true;
                pause = rest(pause);
            }
        }
    }

    private static long rest(long pause) {
        try {
            Thread.sleep(pause);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        return Math.min(pause * 2, 60000);
    }

    /** Shows what is new and takes away what is over. */
    private void put(JSONArray news) throws JSONException {
        NotificationManager m = getSystemService(NotificationManager.class);
        SharedPreferences kept = kept(this);
        boolean first = !kept.contains("co");
        Set<String> before = kept.getStringSet("co", new HashSet<>());
        Set<String> now = new HashSet<>();
        for (int i = 0; i < news.length(); i++) {
            JSONObject one = news.getJSONObject(i);
            String key = one.getString("khoa");
            String kind = one.getString("loai");
            now.add(key);
            // Sessions that were over before this device was paired are no news.
            boolean old = before.contains(key) || first && "xong".equals(kind);
            if (old || !tells(this, kind)) continue;
            m.notify(key, 2, new Notification.Builder(this, NEWS)
                    .setSmallIcon(R.drawable.sign).setContentTitle(one.getString("chu"))
                    .setVisibility(Notification.VISIBILITY_PUBLIC).setAutoCancel(true).setGroup(key)
                    .setContentIntent(open(one.getString("mo"), key.hashCode())).build());
        }
        for (String key : before) {
            if (!now.contains(key)) m.cancel(key, 2);
        }
        kept.edit().putStringSet("co", now).apply();
    }
}
