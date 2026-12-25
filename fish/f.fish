function f --description 'Jump to a folder, or open or list files'
    argparse --name=f --exclusive=v,l v/vim l/list p/project -- $argv
    or return

    set -l scope
    set -q _flag_project; and set scope --project

    if not set -q argv[1]
        if set -q _flag_vim; or set -q _flag_list; or set -q _flag_project
            echo 'usage: f [-v | -l] [-p] <words>' >&2
            return 2
        end
        cd
        return
    end

    if set -q _flag_list
        finder search $scope --limit 10 -- $argv
        return
    end

    if set -q _flag_vim
        set -l file $argv[-1]
        # A file picked from the completion menu is already a full path.
        if not string match -q '/*' -- $file; or not test -f $file
            set file (finder search $scope --files --limit 1 -- $argv | string collect)
            or return
        end
        vim $file
        return
    end

    set -l folder $argv[-1]
    if not string match -q '/*' -- $folder; or not test -d $folder
        set folder (finder search $scope --folders --limit 1 -- $argv | string collect)
        or return
    end
    cd $folder
end
