function f --description 'Jump to the best matching folder'
    if not set -q argv[1]
        cd
        return
    end

    # A folder picked from the completion menu is already a full path.
    if string match -q '/*' -- $argv[-1]; and test -d $argv[-1]
        cd $argv[-1]
        return
    end

    set -l folder (finder search --folders --limit 1 -- $argv | string collect)
    and cd $folder
end
