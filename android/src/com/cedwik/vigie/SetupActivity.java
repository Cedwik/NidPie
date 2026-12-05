package com.cedwik.vigie;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.TextView;

/** Écran de connexion : adresses du serveur et code d'accès. */
public class SetupActivity extends Activity {
    private EditText local, remote, code;
    private TextView error;
    private Button save;

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        setContentView(R.layout.activity_setup);
        local = findViewById(R.id.url_local);
        remote = findViewById(R.id.url_remote);
        code = findViewById(R.id.code);
        error = findViewById(R.id.error);
        save = findViewById(R.id.save);
        local.setText(Api.prefs(this).getString("url_local", ""));
        remote.setText(Api.prefs(this).getString("url_remote", ""));
        code.setText(Api.code(this));
        save.setOnClickListener(v -> submit());
    }

    private void submit() {
        final String l = Api.clean(local.getText().toString());
        final String r = Api.clean(remote.getText().toString());
        final String c = code.getText().toString().trim();
        if (l.isEmpty()) { showError(getString(R.string.err_local)); return; }
        if (c.isEmpty()) { showError(getString(R.string.err_code)); return; }
        error.setVisibility(View.GONE);
        save.setEnabled(false);
        save.setText(R.string.testing);
        new Thread(() -> {
            int tl = Api.test(l, c, 4000);
            int tr = r.isEmpty() ? Api.UNREACHABLE : Api.test(r, c, 6000);
            new Handler(Looper.getMainLooper()).post(() -> {
                save.setEnabled(true);
                save.setText(R.string.save);
                if (tl == Api.BAD_CODE || tr == Api.BAD_CODE) { showError(getString(R.string.err_badcode)); return; }
                if (tl != Api.OK && tr != Api.OK) { showError(getString(R.string.err_unreachable)); return; }
                Api.prefs(this).edit()
                        .putString("url_local", l)
                        .putString("url_remote", r)
                        .putString("code", c)
                        .putString("last_ok", tl == Api.OK ? l : r)
                        .apply();
                WidgetProvider.refreshAll(this);
                startActivity(new Intent(this, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP));
                finish();
            });
        }).start();
    }

    private void showError(String msg) {
        error.setText(msg);
        error.setVisibility(View.VISIBLE);
    }
}
