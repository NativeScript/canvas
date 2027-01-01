//
// Created by Osei Fortune on 05/08/2024.
//

#pragma once

#include "Common.h"
#include <thread>

#include "Caches.h"

#ifdef __ANDROID__

#include <android/looper.h>
#include <cassert>

#endif

#ifdef __APPLE__
#include "NSOperationQueueWrapper.h"
#endif


#include <unistd.h>
#include <fcntl.h>

typedef void(*CompleteCallback)(bool success, void *data);

#ifdef __APPLE__
struct PromiseCallback {
    struct Inner {
        NSOperationQueueWrapper* current_queue = nullptr;
        v8::Isolate *isolate_;
        v8::Persistent<v8::Promise::Resolver> callback_;
        v8::Persistent<v8::Value> error_;
        CompleteCallback completeCallback_;
        CompleteCallback completeCallbackWrapper_;
        bool isPrepared_ = false;
        void* data = nullptr;
        mutable std::mutex mtx;

        Inner(v8::Isolate *isolate, v8::Local<v8::Promise::Resolver> callback,
              CompleteCallback completeCallback) : isolate_(isolate),
                                                   callback_(v8::Persistent<v8::Promise::Resolver>(
                                                           isolate,
                                                           callback)) {
            this->completeCallback_ = completeCallback;
            this->completeCallbackWrapper_ = [](bool success, void *data){
                if(data != nullptr){
                    auto* callback = static_cast<PromiseCallback*>(data);
                    if(callback->inner_ == nullptr || callback->inner_->current_queue == nullptr){
                        return;
                    }

                    callback->inner_->current_queue->addOperation([success, data, callback](){
                        callback->inner_->completeCallback_(success, data);
                     //   delete callback;
                    });
                }
            };
        }

        void setData(void* newData) {
              std::lock_guard<std::mutex> lock(mtx);
              data = newData;
        }


        void* getData() {
            std::lock_guard<std::mutex> lock(mtx);
            return data;
        }

        void prepare(){
            std::lock_guard<std::mutex> lock(mtx);
            if (isolate_ != nullptr) {
                auto cache = Caches::Get(isolate_);
                current_queue = cache->GetMainQueue();
            }
            isPrepared_ = true;
        }

        void execute(bool complete, PromiseCallback* callback){
            std::lock_guard<std::mutex> lock(mtx);
           completeCallbackWrapper_(complete, callback);
        }

        ~Inner(){
            callback_.Reset();
            error_.Reset();
        }
    };

    std::shared_ptr<Inner> inner_;

    void prepare(){
       if( this->inner_ == nullptr){return;}
        this->inner_->prepare();
    }

        void execute(bool complete) {
        if (this->inner_ == nullptr) { return; }
            this->inner_->execute(complete, this);
    }

    explicit PromiseCallback(std::shared_ptr<Inner> inner) : inner_(std::move(inner)) {}

    PromiseCallback(v8::Isolate *isolate, v8::Local<v8::Promise::Resolver> callback,
                    CompleteCallback completeCallback) : inner_(
            std::make_shared<Inner>(isolate, callback, completeCallback)) {}
};
#endif

#ifdef __ANDROID__

struct PromiseCallback {
    struct Inner {
        int fd_[2] = {-1, -1};
        ALooper *looper_ = nullptr;
        v8::Isolate *isolate_;
        v8::Persistent<v8::Promise::Resolver> callback_;
        void *data = nullptr;
        CompleteCallback completeCallback_;
        bool isPrepared_ = false;
        mutable std::mutex mtx;

        Inner(v8::Isolate *isolate, v8::Local<v8::Promise::Resolver> callback,
              CompleteCallback completeCallback) : isolate_(isolate),
                                                   callback_(v8::Persistent<v8::Promise::Resolver>(
                                                           isolate,
                                                           callback)) {
            this->completeCallback_ = completeCallback;
        }

        void prepare() {
            // release previous looper
            if (isPrepared_) {
                ALooper_removeFd(looper_, fd_[0]);
                close(fd_[0]);
                close(fd_[1]);
                fd_[0] = -1;
                fd_[1] = -1;
                ALooper_release(looper_);
            }

            auto res = pipe(fd_);
            assert(res != -1);
            res = fcntl(fd_[1], F_SETFL, O_NONBLOCK);
            assert(res != -1);
            looper_ = ALooper_prepare(0);
            ALooper_acquire(looper_);

            isPrepared_ = true;
        }

        void execute(bool complete, [[maybe_unused]] PromiseCallback *callback) const {
            if (!isPrepared_) { return; }
            write(fd_[1],
                  &complete,
                  sizeof(bool));
        }

        void setData(void *newData) {
            std::lock_guard<std::mutex> lock(mtx);
            data = newData;
        }


        void *getData() {
            std::lock_guard<std::mutex> lock(mtx);
            return data;
        }



        ~Inner() {
            callback_.Reset();
            if (!isPrepared_) {
                return;
            }
            ALooper_removeFd(looper_, fd_[0]);
            close(fd_[0]);
            close(fd_[1]);
            ALooper_release(looper_);
        }
    };

    /** From here on the completion owns this object and has to delete it, as on Apple. */
    void prepare() {
        if (inner_ == nullptr) { return; }
        inner_->prepare();
        auto looper = inner_->looper_;
        auto fd = inner_->fd_[0];
        ALooper_addFd(looper,
                      fd,
                      0,
                      ALOOPER_EVENT_INPUT,
                      [](int fd, int events,
                         void *data) {
                          auto cb = static_cast<PromiseCallback *>(data);
                          bool done = false;
                          read(fd, &done,
                               sizeof(bool));
                          cb->inner_->completeCallback_(done, data);
                          return 0;
                      }, (void *) this);

        inner_->isPrepared_ = true;
    }

    void execute(bool complete) const {
        if (this->inner_ == nullptr) { return; }
        this->inner_->execute(complete, nullptr);
    }

    std::shared_ptr<Inner> inner_;

    explicit PromiseCallback(std::shared_ptr<Inner> inner) : inner_(std::move(inner)) {}

    PromiseCallback(v8::Isolate *isolate, v8::Local<v8::Promise::Resolver> callback,
                    CompleteCallback completeCallback) : inner_(
            std::make_shared<Inner>(isolate, callback, completeCallback)) {}

};

#endif
