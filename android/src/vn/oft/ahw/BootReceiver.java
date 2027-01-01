package vn.oft.ahw;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** Connects again after the device was restarted or the app was updated. */
public final class BootReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        String what = intent.getAction();
        if (Intent.ACTION_BOOT_COMPLETED.equals(what) || Intent.ACTION_MY_PACKAGE_REPLACED.equals(what)) {
            NewsService.again(context);
        }
    }
}
