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

/** Écran de connexion : adresses du serveur, puis identifiant + mot de passe (ou code d'accès du serveur). */
public class SetupActivity extends Activity {
    private EditText local, remote, code, user, pass;
    private TextView error;
    private Button save;

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        setContentView(R.layout.activity_setup);
        local = findViewById(R.id.url_local);
        remote = findViewById(R.id.url_remote);
        code = findViewById(R.id.code);
        user = findViewById(R.id.user);
        pass = findViewById(R.id.pass);
        user.setText(Api.prefs(this).getString("user", ""));
        error = findViewById(R.id.error);
        save = findViewById(R.id.save);
        local.setText(Api.prefs(this).getString("url_local", ""));
        remote.setText(Api.prefs(this).getString("url_remote", ""));
        // ancienne adresse en http : on explique pourquoi il faut la remplacer
        String oldL = Api.prefs(this).getString("url_local", ""), oldR = Api.prefs(this).getString("url_remote", "");
        if ((!oldL.isEmpty() && !Api.secure(Api.clean(oldL))) || (!oldR.isEmpty() && !Api.secure(Api.clean(oldR)))) showError(getString(R.string.err_https));
        // un jeton de session (64 caractères) n'est pas montré : seul un vrai code d'accès l'est
        String saved = Api.code(this);
        code.setText(saved.length() == 64 && saved.matches("[0-9a-f]+") ? "" : saved);
        save.setOnClickListener(v -> submit());
    }

    private void submit() {
        final String l = Api.clean(local.getText().toString());
        final String r = Api.clean(remote.getText().toString());
        final String c = code.getText().toString().trim();
        final String u = user.getText().toString().trim();
        final String p = pass.getText().toString();
        final String kept = Api.code(this);
        // mot de passe vide avec le même identifiant : on garde le jeton déjà enregistré
        final boolean keepToken = !u.isEmpty() && p.isEmpty() && c.isEmpty() && u.equals(Api.prefs(this).getString("user", "")) && kept.length() == 64;
        if (l.isEmpty()) { showError(getString(R.string.err_local)); return; }
        if (!Api.secure(l) || (!r.isEmpty() && !Api.secure(r))) { showError(getString(R.string.err_https)); return; }
        if (u.isEmpty() && c.isEmpty()) { showError(getString(R.string.err_code)); return; }
        if (!u.isEmpty() && p.isEmpty() && !keepToken && c.isEmpty()) { showError(getString(R.string.err_pass)); return; }
        error.setVisibility(View.GONE);
        save.setEnabled(false);
        save.setText(R.string.testing);
        new Thread(() -> {
            String token = c;
            String loginErr = null;
            if (keepToken) token = kept;
            else if (!u.isEmpty() && !p.isEmpty()) {
                Api.Login lg = Api.login(l, u, p, 4000);
                if (lg.status == Api.UNREACHABLE && !r.isEmpty()) lg = Api.login(r, u, p, 6000);
                if (lg.status == Api.OK) token = lg.token;
                else loginErr = lg.status == Api.BAD_CODE ? getString(R.string.err_badlogin) : getString(R.string.err_unreachable);
            }
            final String tok = token;
            int tl = loginErr != null ? Api.UNREACHABLE : Api.test(l, tok, 4000);
            int tr = loginErr != null || r.isEmpty() ? Api.UNREACHABLE : Api.test(r, tok, 6000);
            final String le = loginErr;
            new Handler(Looper.getMainLooper()).post(() -> {
                save.setEnabled(true);
                save.setText(R.string.save);
                if (le != null) { showError(le); return; }
                if (tl == Api.BAD_CODE || tr == Api.BAD_CODE) { showError(getString(u.isEmpty() ? R.string.err_badcode : R.string.err_badlogin)); return; }
                if (tl != Api.OK && tr != Api.OK) { showError(getString(R.string.err_unreachable)); return; }
                Api.prefs(this).edit()
                        .putString("url_local", l)
                        .putString("url_remote", r)
                        .putString("code", tok)
                        .putString("user", u.isEmpty() ? "" : u)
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
