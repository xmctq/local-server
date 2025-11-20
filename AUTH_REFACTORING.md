# Authentication Routes Refactoring

## Summary

Successfully moved authentication routes from hardcoded server logic to configurable routes with static HTML files.

## Changes Made

### 1. **Created Static HTML Files**

All auth pages are now in `www/server1/auth/` and `www/server1/protected/`:

- `www/server1/auth/login.html` - Login form with styled UI
- `www/server1/auth/secret.html` - Secret page (requires auth)
- `www/server1/protected/dashboard.html` - Protected dashboard
- `www/server1/protected/admin.html` - Admin panel

### 2. **Updated Configuration** (`config.json`)

Added auth routes to server1:

```json
{
  "path": "/login",
  "methods": ["GET", "POST"],
  "root": "www/server1/auth",
  "index": "login.html"
},
{
  "path": "/secret",
  "methods": ["GET"],
  "root": "www/server1/auth",
  "index": "secret.html",
  "requires_auth": true
},
{
  "path": "/protected/",
  "methods": ["GET"],
  "root": "www/server1/protected",
  "requires_auth": true
},
{
  "path": "/logout",
  "methods": ["GET", "POST"],
  "redirect": "/"
}
```

### 3. **Added `requires_auth` Field**

- Added `requires_auth: Option<bool>` to `RouteConfig` struct
- Routes can now specify authentication requirements in config

### 4. **Refactored Routing Logic** (`src/server/routing.rs`)

**Before:**
- Hardcoded checks for `/login`, `/logout`, `/secret`, `/protected/*`
- Hardcoded HTML content in routing logic
- Auth logic mixed with routing logic

**After:**
- Only special handling for `/logout` (executes logout action)
- Only special handling for `/login` POST (processes credentials)
- All other routes use standard file serving with `requires_auth` check
- Auth check now based on route config, not hardcoded paths
- Cleaner separation of concerns

### 5. **Benefits**

✅ **Configurability**: Auth routes can be added/removed in config.json
✅ **Maintainability**: HTML content in separate files, easier to edit
✅ **Flexibility**: Can easily add more protected routes
✅ **Testing**: Can configure different auth routes per server
✅ **Separation**: Auth logic separated from presentation

## Testing Auth Routes

### Test Login
```bash
# GET login page
curl http://localhost:8080/login

# POST login credentials
curl -X POST -d "username=admin&password=admin" http://localhost:8080/login -c cookies.txt
```

### Test Protected Routes
```bash
# Try without auth (should redirect to login)
curl http://localhost:8080/secret

# Try with auth (should show secret page)
curl -b cookies.txt http://localhost:8080/secret

# Protected dashboard
curl -b cookies.txt http://localhost:8080/protected/dashboard

# Protected admin panel
curl -b cookies.txt http://localhost:8080/protected/admin
```

### Test Logout
```bash
# Logout
curl -b cookies.txt http://localhost:8080/logout

# Try protected page after logout (should redirect to login)
curl -b cookies.txt http://localhost:8080/secret
```

## How It Works

1. **Login GET** → Serves static HTML from `www/server1/auth/login.html`
2. **Login POST** → Special handler processes credentials, sets session cookie
3. **Protected Routes** → Check `requires_auth` flag, verify session, serve file
4. **Logout** → Special handler clears session, redirects to home

## Adding More Protected Routes

Simply add to config.json:

```json
{
  "path": "/admin-panel",
  "methods": ["GET"],
  "root": "www/server1/admin",
  "requires_auth": true
}
```

No code changes needed!

## Migrating to Other Servers

To add auth to server2, simply:

1. Copy auth files to `www/server2/auth/`
2. Add routes to server2 config
3. Done! Each server has independent auth system

## Code Organization

```
src/
  auth/mod.rs         → Session management, login/logout handlers
  server/routing.rs   → Route matching, auth checks, file serving
  config/mod.rs       → Route configuration with requires_auth

www/
  server1/
    auth/             → Login and secret pages
      login.html
      secret.html
    protected/        → Protected dashboard pages
      dashboard.html
      admin.html
```

Clean separation between auth logic, routing, and presentation! ✨
