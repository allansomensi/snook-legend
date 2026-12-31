package app.snooklegend;

import android.Manifest;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;

/**
 * Shows the game's notifications: the ones of the running game
 * (MainActivity.notify) and the reminders (ReminderReceiver), which come
 * with the game closed. Nothing here touches the native library.
 */
final class Notices {
    /** The game is on the screen: no reminder is needed. */
    static volatile boolean onScreen;

    private Notices() {}

    /** Shows `text` under `title`; tapping it opens the game. The channel is
     *  how the player finds it in the system's settings. False when the
     *  player doesn't allow notifications. */
    static boolean show(Context context, String channel, CharSequence channelName, int importance,
                        int id, String title, String text) {
        if (Build.VERSION.SDK_INT >= 33
                && context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                    != PackageManager.PERMISSION_GRANTED) {
            return false;
        }
        NotificationManager nm =
            (NotificationManager) context.getSystemService(Context.NOTIFICATION_SERVICE);
        if (nm == null) {
            return false;
        }
        // Made again with the same id, it only takes the new name (the
        // player may have changed the game's language).
        nm.createNotificationChannel(new NotificationChannel(channel, channelName, importance));
        Intent open = new Intent(context, MainActivity.class)
            .setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        PendingIntent tap = PendingIntent.getActivity(context, 0, open,
            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        int icon = context.getResources()
            .getIdentifier("ic_notification", "drawable", context.getPackageName());
        Notification n = new Notification.Builder(context, channel)
            .setSmallIcon(icon != 0 ? icon : context.getApplicationInfo().icon)
            .setContentTitle(title)
            .setContentText(text)
            .setStyle(new Notification.BigTextStyle().bigText(text))
            .setColor(0xFF1F7A47)
            .setCategory(id == MainActivity.NOTIFICATION_ID
                ? Notification.CATEGORY_MESSAGE : Notification.CATEGORY_REMINDER)
            .setContentIntent(tap)
            .setAutoCancel(true)
            .build();
        nm.notify(id, n);
        return true;
    }
}
