# RXTerm session export (RXS 1.0, bug_capture)

## Summary

3 commands, 1 failed. npm test failed: Cannot find module './config'.

## Timeline

| # | Command | Exit | Duration | cwd |
|---|---|---|---|---|
| 1 | `cd ~/projects/api` | 0 | 0.0s | ~/projects/api |
| 2 | `curl -H "Authorization: Bearer [REDACTED:api_key:1]" https://api.example.com/health` | 0 | 0.3s | ~/projects/api |
| 3 | `npm test` | 1 | 4.8s | ~/projects/api |

## Commands

### [1] cd ~/projects/api  (exit 0, 0.0s, cwd ~/projects/api)

    $ cd ~/projects/api

### [2] curl -H "Authorization: Bearer [REDACTED:api_key:1]" https://api.example.com/health  (exit 0, 0.3s, cwd ~/projects/api)

    $ curl -H "Authorization: Bearer [REDACTED:api_key:1]" https://api.example.com/health
    ok

### [3] npm test  (exit 1, 4.8s, cwd ~/projects/api, branch main*)

    $ npm test
    Error: Cannot find module './config'

## What I expected

Expected tests to pass after adding config.ts.
