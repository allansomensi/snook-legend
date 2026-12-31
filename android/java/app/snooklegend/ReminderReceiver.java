package app.snooklegend;

import android.app.AlarmManager;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.util.Log;

import java.util.Calendar;

/**
 * The reminders: the daily streak about to end, the weekly cup about to
 * start. The game says when each is due and in which words, while it runs
 * (crates/client/src/reminders.rs); the system's alarm wakes this up then,
 * with the game closed. No server and no push service take part. At most
 * one a day, and none while the game is on the screen.
 */
public final class ReminderReceiver extends BroadcastReceiver {
    private static final String CHANNEL = "reminders";
    private static final int NOTIFICATION_ID = 2;
    private static final String LAST_DAY = "last_reminder";
    private static final String TEXT = "text";
    private static final String CHANNEL_NAME = "channel";
    /** The most reminders waiting at a time. */
    private static final int MOST = 4;

    /** Replaces the reminders waiting: a line each in `list`, the Unix time
     *  in seconds, a tab and the text (empty: none). */
    static void schedule(Context context, String list, String channelName) {
        AlarmManager alarms = (AlarmManager) context.getSystemService(Context.ALARM_SERVICE);
        if (alarms == null) {
            return;
        }
        String[] lines = list.isEmpty() ? new String[0] : list.split("\n");
        for (int i = 0; i < MOST; i++) {
            int tab = i < lines.length ? lines[i].indexOf('\t') : -1;
            Intent due = new Intent(context, ReminderReceiver.class);
            if (tab < 0) {
                PendingIntent old = PendingIntent.getBroadcast(context, i, due,
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_NO_CREATE);
                if (old != null) {
                    alarms.cancel(old);
                    old.cancel();
                }
                continue;
            }
            due.putExtra(TEXT, lines[i].substring(tab + 1)).putExtra(CHANNEL_NAME, channelName);
            PendingIntent wake = PendingIntent.getBroadcast(context, i, due,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
            // Around that time is enough: an exact alarm would need a
            // permission of its own.
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP,
                Long.parseLong(lines[i].substring(0, tab)) * 1000L, wake);
        }
    }

    /** The game was opened: a reminder still in the shade has done its job. */
    static void clear(Context context) {
        NotificationManager nm =
            (NotificationManager) context.getSystemService(Context.NOTIFICATION_SERVICE);
        if (nm != null) {
            nm.cancel(NOTIFICATION_ID);
        }
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        try {
            String text = intent.getStringExtra(TEXT);
            if (text == null || text.isEmpty() || Notices.onScreen) {
                return;
            }
            Calendar now = Calendar.getInstance();
            int today = now.get(Calendar.YEAR) * 1000 + now.get(Calendar.DAY_OF_YEAR);
            SharedPreferences prefs =
                context.getSharedPreferences(MainActivity.PREFS, Context.MODE_PRIVATE);
            if (prefs.getInt(LAST_DAY, 0) == today) {
                return;
            }
            String title = context.getApplicationInfo()
                .loadLabel(context.getPackageManager()).toString();
            String channelName = intent.getStringExtra(CHANNEL_NAME);
            if (Notices.show(context, CHANNEL, channelName == null ? title : channelName,
                    NotificationManager.IMPORTANCE_DEFAULT, NOTIFICATION_ID, title, text)) {
                prefs.edit().putInt(LAST_DAY, today).apply();
            }
        } catch (Exception e) {
            Log.w(MainActivity.TAG, "reminder: " + e);
        }
    }
}
