package com.cedwik.vigie;

import android.app.job.JobParameters;
import android.app.job.JobService;

/** Tâche périodique : rafraîchit le widget. */
public class UpdateJob extends JobService {
    @Override
    public boolean onStartJob(JobParameters p) {
        new Thread(() -> {
            WidgetProvider.render(getApplicationContext());
            jobFinished(p, false);
        }).start();
        return true;
    }

    @Override
    public boolean onStopJob(JobParameters p) { return true; }
}
