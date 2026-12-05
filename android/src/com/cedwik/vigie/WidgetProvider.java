package com.cedwik.vigie;

import android.app.PendingIntent;
import android.app.job.JobInfo;
import android.app.job.JobScheduler;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.view.View;
import android.widget.RemoteViews;


/** Widget Vigie : liste défilante de la liste de suivi (favoris en premier). */
public class WidgetProvider extends AppWidgetProvider {
    static final String ACTION_REFRESH = "com.cedwik.vigie.REFRESH";
    private static final int JOB_ID = 42;

    @Override
    public void onUpdate(Context c, AppWidgetManager m, int[] ids) {
        schedule(c);
        update(c, goAsync());
    }

    @Override
    public void onEnabled(Context c) { schedule(c); }

    @Override
    public void onDisabled(Context c) {
        JobScheduler js = c.getSystemService(JobScheduler.class);
        if (js != null) js.cancel(JOB_ID);
    }

    @Override
    public void onReceive(Context c, Intent i) {
        if (ACTION_REFRESH.equals(i.getAction())) {
            update(c, goAsync());
            return;
        }
        super.onReceive(c, i);
    }

    /** Mise à jour toutes les 15 minutes environ (le minimum autorisé par Android). */
    static void schedule(Context c) {
        JobScheduler js = c.getSystemService(JobScheduler.class);
        if (js == null) return;
        js.schedule(new JobInfo.Builder(JOB_ID, new ComponentName(c, UpdateJob.class))
                .setPeriodic(15 * 60 * 1000L)
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setPersisted(true)
                .build());
    }

    static void refreshAll(Context c) {
        Intent i = new Intent(c, WidgetProvider.class).setAction(ACTION_REFRESH);
        c.sendBroadcast(i);
    }

    private static void update(Context c, PendingResult pr) {
        new Thread(() -> {
            try {
                render(c);
            } finally {
                if (pr != null) pr.finish();
            }
        }).start();
    }

    /** Prépare le cadre du widget et demande le rechargement de la liste (les cours sont lus par WidgetService). */
    static void render(Context c) {
        AppWidgetManager m = AppWidgetManager.getInstance(c);
        int[] ids = m.getAppWidgetIds(new ComponentName(c, WidgetProvider.class));
        if (ids.length == 0) return;
        RemoteViews v = new RemoteViews(c.getPackageName(), R.layout.widget_vigie);
        int flags = PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE;
        v.setOnClickPendingIntent(R.id.refresh, PendingIntent.getBroadcast(c, 0,
                new Intent(c, WidgetProvider.class).setAction(ACTION_REFRESH), flags));
        v.setOnClickPendingIntent(R.id.title, PendingIntent.getActivity(c, 100, new Intent(c, MainActivity.class), flags));
        v.setOnClickPendingIntent(R.id.settings, PendingIntent.getActivity(c, 101, new Intent(c, SetupActivity.class), flags));

        if (!Api.configured(c)) {
            v.setViewVisibility(R.id.list, View.GONE);
            v.setViewVisibility(R.id.message, View.VISIBLE);
            v.setTextViewText(R.id.message, c.getString(R.string.widget_setup));
            v.setOnClickPendingIntent(R.id.message, PendingIntent.getActivity(c, 101, new Intent(c, SetupActivity.class), flags));
            m.updateAppWidget(ids, v);
            return;
        }
        v.setViewVisibility(R.id.list, View.VISIBLE);
        v.setViewVisibility(R.id.message, View.GONE);
        v.setRemoteAdapter(R.id.list, new Intent(c, WidgetService.class));
        v.setEmptyView(R.id.list, R.id.message);
        // modèle d'ouverture : chaque ligne y ajoute son symbole (il doit donc être modifiable, vers notre seule appli)
        int tpl = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
        v.setPendingIntentTemplate(R.id.list, PendingIntent.getActivity(c, 200, new Intent(c, MainActivity.class), tpl));
        m.updateAppWidget(ids, v);
        m.notifyAppWidgetViewDataChanged(ids, R.id.list);
    }
}
