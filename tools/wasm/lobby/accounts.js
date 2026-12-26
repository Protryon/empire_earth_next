import {fingerprint, id, json, problem, requestBody, seal, token, verify} from "./contract.js";

const accessSeconds = 15 * 60;
const month = 30 * 24 * 60 * 60_000;

function account({id, name, email, created}) {
    return {id, name, email, created, emailVerified:false};
}

function unique(db, name, email, except = "") {
    if (db.one("SELECT 1 FROM people WHERE name=? AND id<>?", name, except)) throw problem("name_taken");
    if (email && db.one("SELECT 1 FROM people WHERE email=? AND id<>?", email, except)) throw problem("email_taken");
}

function strength(name, password) {
    if (name.trim().toLowerCase() === password.trim().toLowerCase()) throw problem("weak_password");
}

function issue(db, user, access, refresh, status) {
    db.exec("INSERT INTO sessions VALUES(?,?,?,?,?)", access.hash, refresh.hash, user.id,
        Date.now() + accessSeconds * 1000, Date.now() + month);
    return json({accessToken:access.value, refreshToken:refresh.value, expiresIn:accessSeconds, account:account(user)}, status);
}

export async function create(db, input) {
    const {name, email, password} = requestBody("CreateAccount", input);
    strength(name, password);
    const [access, refresh] = await Promise.all([token(), token()]);
    unique(db, name, email);
    const key = id();
    return db.transaction(() => {
        db.exec("INSERT INTO people(id,name,created,email,verifier,seen) VALUES(?,?,?,?,?,?)",
            key, name, new Date().toISOString(), email, seal(password), Date.now());
        return issue(db, db.person(key), access, refresh, 201);
    });
}

// A guest owns no permanent account, email or refresh token. The marker is
// outside the account alphabet, so a guest cannot impersonate an account.
export async function guest(db, {name}) {
    if (name === "") name = "Guest" + id().slice(0, 6);
    if (typeof name !== "string" || !name.trim() || name.trim() !== name ||
        [...name].length > 24 || /[\p{C}\p{Zl}\p{Zp}]/u.test(name)) throw problem("invalid");
    const access = await token();
    const user = {id:id(), name:"~" + name, created:new Date().toISOString()};
    unique(db, user.name);
    const expiresIn = 24 * 60 * 60;
    const until = Date.now() + expiresIn * 1000;
    db.transaction(() => {
        db.exec("INSERT INTO people(id,name,created,seen) VALUES(?,?,?,?)",
            user.id, user.name, user.created, Date.now());
        db.exec("INSERT INTO sessions VALUES(?,NULL,?,?,?)", access.hash, user.id, until, until);
    });
    return json({id:user.id, name:user.name, account:account({...user, email:""}), expiresIn,
        accessToken:access.value}, 201);
}

export async function signIn(db, input) {
    const body = requestBody("SignIn", input);
    const [access, refresh, old] = await Promise.all([
        token(), token(), body.grant === "refresh" ? fingerprint(body.refreshToken) : null,
    ]);
    return db.transaction(() => {
        let user;
        if (old) {
            const previous = db.one("SELECT person FROM sessions WHERE refresh=? AND renew>?", old, Date.now());
            if (!previous) throw problem("bad_credentials");
            user = db.person(previous.person);
            db.exec("DELETE FROM sessions WHERE refresh=?", old);
        } else {
            user = db.one("SELECT * FROM people WHERE name=? AND email IS NOT NULL", body.name);
            if (!verify(body.password, user?.verifier)) throw problem("bad_credentials");
        }
        if (!user) throw problem("bad_credentials");
        return issue(db, user, access, refresh, 200);
    });
}

export async function authenticate(db, request) {
    const match = /^Bearer ([a-f0-9]{64})$/i.exec(request.headers.get("Authorization") || "");
    if (!match) throw problem("unauthorized");
    const key = await fingerprint(match[1]);
    const link = db.one("SELECT person FROM sessions WHERE access=? AND expires>?", key, Date.now());
    const user = link && db.person(link.person);
    if (!user) throw problem("unauthorized");
    return {...user, access:key};
}

export function me(db, method, user, body, end) {
    if (!user.email) throw problem("forbidden");
    if (method === "GET") return json(account(user));
    if (method === "DELETE") {
        const {password} = requestBody("DeleteAccount", body);
        if (!verify(password, user.verifier)) throw problem("wrong_password");
        end(user, true);
        return json(null);
    }
    if (method !== "PATCH") throw problem("not_found");
    const {currentPassword, newPassword, email} = requestBody("UpdateAccount", body);
    if (!newPassword && !email) return json(account(user));
    if (!currentPassword) throw problem("invalid");
    if (!verify(currentPassword, user.verifier)) throw problem("wrong_password");
    if (newPassword) strength(user.name, newPassword);
    if (email) unique(db, user.name, email, user.id);
    const verifier = newPassword ? seal(newPassword) : user.verifier;
    db.exec("UPDATE people SET email=?,verifier=? WHERE id=?", email ?? user.email, verifier, user.id);
    if (newPassword) {
        db.exec("DELETE FROM sessions WHERE person=? AND access<>?", user.id, user.access);
        db.exec("UPDATE sessions SET refresh=NULL,renew=expires WHERE access=?", user.access);
    }
    return json(account(db.person(user.id)));
}
