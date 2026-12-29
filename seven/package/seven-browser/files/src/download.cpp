// SPDX-License-Identifier: MIT
#include "download.hpp"
#include <gio/gio.h>
#include <glib/gstdio.h>
#include <cerrno>
#include <memory>

namespace {
constexpr auto scanner = "/usr/bin/seven-scan";
struct Check {
    std::function<void(Download::Result)> done;
    GSubprocess *process;
    std::string path;
    guint timer = 0;
};

bool unchanged(const struct stat &a, const struct stat &b) {
    return a.st_dev == b.st_dev && a.st_ino == b.st_ino && a.st_size == b.st_size &&
           a.st_ctim.tv_sec == b.st_ctim.tv_sec && a.st_ctim.tv_nsec == b.st_ctim.tv_nsec;
}
}

Download::~Download() {
    if (!folder.empty()) {
        if (!staged.empty()) {
            g_remove(staged.c_str());
            g_remove((staged + ".wkdownload").c_str());
        }
        g_rmdir(folder.c_str());
    }
}

bool Download::prepare(const std::string &destination) {
    if (!target.empty() || !g_path_is_absolute(destination.c_str())) return false;
    target = destination;
    if (!g_file_test(scanner,GFileTest(G_FILE_TEST_EXISTS | G_FILE_TEST_IS_SYMLINK))) {
        staged = target;
        return true;
    }
    GStatBuf info{};
    if (!g_lstat(target.c_str(),&info)) {
        if (!S_ISREG(info.st_mode)) return false;
        original = info;
    } else if (errno != ENOENT) return false;
    auto *parent = g_path_get_dirname(target.c_str());
    auto *dir = g_build_filename(parent,".seven-browser-XXXXXX",nullptr);
    g_free(parent);
    if (g_mkdtemp_full(dir,0700)) folder = dir;
    g_free(dir);
    if (folder.empty()) return false;
    auto *name = g_path_get_basename(target.c_str());
    staged = folder + "/" + name;
    g_free(name);
    return true;
}

bool Download::publish() {
    if (folder.empty()) return staged == target && !target.empty();
    GStatBuf info{};
    // A long scan must not overwrite a different file or publish modified data.
    if (!g_lstat(target.c_str(),&info)) {
        if (!original || !unchanged(*original,info)) return false;
    } else if (original || errno != ENOENT) return false;
    if (!sample || g_lstat(staged.c_str(),&info) || !unchanged(*sample,info)
        || g_chmod(staged.c_str(),0600) || g_rename(staged.c_str(),target.c_str())) return false;
    staged.clear();
    return true;
}

void Download::scan(std::function<void(Result)> done) {
    if (folder.empty()) {
        done(Result::Unavailable);
        return;
    }
    GStatBuf info{};
    if (g_lstat(staged.c_str(),&info) || !S_ISREG(info.st_mode) || info.st_nlink != 1) {
        done(Result::Removed);
        return;
    }
    sample = info;
    auto *process = g_subprocess_new(GSubprocessFlags(G_SUBPROCESS_FLAGS_STDOUT_SILENCE |
        G_SUBPROCESS_FLAGS_STDERR_SILENCE),nullptr,scanner,"--check",staged.c_str(),nullptr);
    if (!process) {
        done(Result::Unverified);
        return;
    }
    auto *job = new Check{std::move(done),process,staged};
    job->timer = g_timeout_add_seconds(180,+[](gpointer data) -> gboolean {
        auto *job = static_cast<Check*>(data);
        job->timer = 0;
        g_subprocess_force_exit(job->process);
        return G_SOURCE_REMOVE;
    },job);
    g_subprocess_wait_async(process,nullptr,+[](GObject *object,GAsyncResult *result,gpointer data) {
        std::unique_ptr<Check> job(static_cast<Check*>(data));
        auto *process = G_SUBPROCESS(object);
        int code = 2;
        if (g_subprocess_wait_finish(process,result,nullptr) && job->timer && g_subprocess_get_if_exited(process))
            code = g_subprocess_get_exit_status(process);
        if (job->timer) g_source_remove(job->timer);
        g_object_unref(job->process);
        // The real-time monitor may have isolated this file before --check opened it.
        if (code == 1) job->done(Result::Blocked);
        else if (!g_file_test(job->path.c_str(),G_FILE_TEST_IS_REGULAR)) job->done(Result::Removed);
        else job->done(code == 0 ? Result::Clear : Result::Unverified);
    },job);
}
