-- Build with osacompile as described in docs/voice-status.md.
try
    set summary to do shell script "unset PARLEY_URL PARLEY_TOKEN; \"$HOME/.cargo/bin/parley\" status"
on error number errorCode
    if errorCode is 3 then
        set summary to "Sign in with parley login in Terminal, then try again."
    else
        set summary to "Parley status unavailable. Check the CLI in Terminal."
    end if
end try
display dialog summary with title "Parley Status" buttons {"Done"} default button "Done" giving up after 30
