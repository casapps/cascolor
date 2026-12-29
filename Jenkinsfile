pipeline {
    agent { label 'docker' }
    options {
        skipDefaultCheckout()
        timestamps()
        timeout(time: 90, unit: 'MINUTES')
    }
    triggers {
        cron('H 4 * * 1')
    }
    environment {
        BUILD_IMAGE = 'casjaysdev/rust:latest'
        REGISTRY = "${env.REGISTRY ?: 'ghcr.io'}"
        DOCKER_REGISTRY = "${env.DOCKER_REGISTRY ?: 'docker.io'}"
        JENKINS_PACKAGE_CREDENTIAL_ID = "${env.JENKINS_PACKAGE_CREDENTIAL_ID ?: 'github-package-token'}"
        JENKINS_RELEASE_CREDENTIAL_ID = "${env.JENKINS_RELEASE_CREDENTIAL_ID ?: 'github-release-token'}"
        JENKINS_EXTERNAL_REGISTRY_CREDENTIAL_ID = "${env.JENKINS_EXTERNAL_REGISTRY_CREDENTIAL_ID ?: 'dockerhub-package-token'}"
    }
    stages {
        stage('Checkout') {
            steps {
                checkout scm
                script {
                    def remote = env.GIT_URL ?: sh(script: 'git config --get remote.origin.url', returnStdout: true).trim()
                    def match = (remote.replaceAll(/\.git$/, '') =~ /(?:[:\/])([^:\/]+)\/([^:\/]+)$/)
                    if (!match.matches()) {
                        error('Could not derive project organization and name from the Git remote.')
                    }
                    env.PROJECT_ORG = match[0][1]
                    env.PROJECT_NAME = match[0][2]
                    env.PROJECT_URL = remote.replaceAll(/\.git$/, '').replaceFirst(/^git@([^:]+):/, 'https://$1/')
                }
            }
        }
        stage('Quality') {
            parallel {
                stage('Lint') {
                    steps {
                        script {
                            docker.image(env.BUILD_IMAGE).inside('--user 0:0') {
                                sh 'cargo fmt --all --check'
                                sh 'cargo clippy --workspace --all-targets --no-default-features -- -D warnings'
                                sh 'cargo clippy --workspace --all-targets --all-features -- -D warnings'
                            }
                        }
                    }
                }
                stage('Test') {
                    steps {
                        script {
                            docker.image(env.BUILD_IMAGE).inside('--user 0:0') {
                                sh '''
                                    set -eu
                                    BUILD_EPOCH="$(date -u +%s)"
                                    export BUILD_EPOCH
                                    export APP_UID=1000 APP_GID=1000 PYTHONDONTWRITEBYTECODE=1
                                    run_root="${TMPDIR:-/tmp}/${PROJECT_NAME}/runs"
                                    mkdir -p "$run_root"
                                    COVDIR="$(mktemp -d "$run_root/coverage-XXXXXX")"
                                    trap 'rm -r -- "$COVDIR"' EXIT
                                    export TMPDIR="$COVDIR" CARGO_TARGET_DIR="$run_root/cargo-target"
                                    PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tests -p '*_tests.py'
                                    cargo test --workspace --no-default-features --no-fail-fast
                                    cargo test --workspace --all-features --no-fail-fast
                                    cargo doc --workspace --no-deps
                                    cargo tarpaulin --engine Llvm --workspace --all-features \\
                                      --exclude-files 'src/gui/**' 'src/vendor/**' \\
                                      --out Xml --fail-under 60
                                    python3 scripts/check-license-drift.py
                                '''
                            }
                        }
                    }
                }
            }
        }
        stage('Build') {
            steps {
                script {
                    docker.image(env.BUILD_IMAGE).inside('--user 0:0') {
                        sh '''
                            set -eu
                            BUILD_EPOCH="$(date -u +%s)"
                            export BUILD_EPOCH
                            cargo --config .cargo/release-paths.toml build --release --target x86_64-unknown-linux-musl
                        '''
                    }
                }
            }
        }
        stage('Security') {
            parallel {
                stage('Secret scan') {
                    steps {
                        script {
                            def scanArgs = '--results=verified --exclude-paths=.github/trufflehog-exclude.txt --fail'
                            if (env.CHANGE_ID) {
                                scanArgs = "--since-commit=${env.CHANGE_TARGET} --branch=${env.GIT_COMMIT} --results=verified,unknown --exclude-paths=.github/trufflehog-exclude.txt --fail"
                            } else if (env.GIT_PREVIOUS_SUCCESSFUL_COMMIT) {
                                scanArgs = "--since-commit=${env.GIT_PREVIOUS_SUCCESSFUL_COMMIT} --branch=${env.GIT_COMMIT} --results=verified,unknown --exclude-paths=.github/trufflehog-exclude.txt --fail"
                            }
                            docker.image('trufflesecurity/trufflehog:3.99.0@sha256:39ee0643ae620664287bcc95f133f3fc8484590d6ca4e7105d96b90dac4b9f6f').inside('--entrypoint=""') {
                                sh "trufflehog git file://. ${scanArgs}"
                            }
                        }
                    }
                }
                stage('Workflow policy') {
                    steps {
                        sh '''
                            set -eu
                            python3 scripts/check-workflow-policy.py
                            if grep -R -nE '^[[:space:]]*pull_request_target:' .github/workflows .gitea/workflows .forgejo/workflows 2>/dev/null; then
                                echo "ERROR: pull_request_target is forbidden for untrusted code." >&2
                                exit 1
                            fi
                            matches="$(grep -R -nE '^[[:space:]]*uses:[[:space:]]*[^[:space:]@]+@[[:alnum:]_.-]+' .github/workflows .gitea/workflows .forgejo/workflows 2>/dev/null || true)"
                            if [ -n "$matches" ] && printf '%s\n' "$matches" | grep -Ev '@[0-9a-f]{40}([[:space:]]|$)'; then
                                echo "ERROR: every third-party action must use a full 40-character commit SHA." >&2
                                exit 1
                            fi
                        '''
                    }
                }
                stage('Cargo audit and policy') {
                    steps {
                        script {
                            docker.image(env.BUILD_IMAGE).inside('--user 0:0') {
                                sh 'cargo audit'
                                sh 'cargo deny check licenses advisories bans sources'
                            }
                        }
                    }
                }
                stage('Container image scan') {
                    steps {
                        script {
                            docker.image('docker:27.5.1-cli@sha256:851f91d241214e7c6db86513b270d58776379aacc5eb9c4a87e5b47115e3065c').inside('-v /var/run/docker.sock:/var/run/docker.sock') {
                                sh '''
                                    set -eu
                                    BUILD_EPOCH="$(date -u +%s)"
                                    BUILD_DATE="$(date -u -d "@$BUILD_EPOCH" +%Y-%m-%dT%H:%M:%SZ)"
                                    COMMIT_ID="$(git rev-parse --short=7 HEAD)"
                                    docker buildx create --use
                                    docker buildx build --load --provenance=false --file docker/Dockerfile \\
                                      --build-arg PROJECT_ORG="$PROJECT_ORG" --build-arg PROJECT_NAME="$PROJECT_NAME" \\
                                      --build-arg VERSION=devel --build-arg COMMIT_ID="$COMMIT_ID" \\
                                      --build-arg BUILD_EPOCH="$BUILD_EPOCH" --build-arg BUILD_DATE="$BUILD_DATE" \\
                                      --tag "scan-target:$COMMIT_ID" .
                                '''
                                docker.image('aquasec/trivy:0.70.0@sha256:be1190afcb28352bfddc4ddeb71470835d16462af68d310f9f4bca710961a41e').inside('-v /var/run/docker.sock:/var/run/docker.sock') {
                                    sh 'trivy image --exit-code 1 --severity CRITICAL,HIGH scan-target:$(git rev-parse --short=7 HEAD)'
                                }
                            }
                        }
                    }
                }
            }
        }
        stage('Release') {
            when {
                tag pattern: '^[vV]?[0-9]+\\.[0-9]+\\.[0-9]+$', comparator: 'REGEXP'
            }
            steps {
                script {
                    docker.image(env.BUILD_IMAGE).inside('--user 0:0') {
                        sh '''
                            set -eu
                            VERSION="${TAG_NAME#[vV]}"
                            COMMIT_ID="$(git rev-parse --short=7 HEAD)"
                            BUILD_EPOCH="$(date -u +%s)"
                            export VERSION COMMIT_ID BUILD_EPOCH
                            run_root="${TMPDIR:-/tmp}/${PROJECT_NAME}/runs"
                            mkdir -p "$run_root"
                            export CARGO_TARGET_DIR="$run_root/release-target"
                            release_dir="release-assets"
                            mkdir -p "$release_dir"
                            for target in x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-pc-windows-gnu aarch64-pc-windows-gnullvm x86_64-apple-darwin aarch64-apple-darwin x86_64-unknown-freebsd; do
                              if [ "$target" = x86_64-unknown-linux-musl ]; then
                                cargo --config .cargo/release-paths.toml build --release --target "$target"
                              else
                                cargo --config .cargo/release-paths.toml zigbuild --release --target "$target"
                              fi
                              case "$target" in
                                x86_64-unknown-linux-musl) output="$PROJECT_NAME-linux-amd64" ;;
                                aarch64-unknown-linux-musl) output="$PROJECT_NAME-linux-arm64" ;;
                                x86_64-pc-windows-gnu) output="$PROJECT_NAME-windows-amd64.exe" ;;
                                aarch64-pc-windows-gnullvm) output="$PROJECT_NAME-windows-arm64.exe" ;;
                                x86_64-apple-darwin) output="$PROJECT_NAME-darwin-amd64" ;;
                                aarch64-apple-darwin) output="$PROJECT_NAME-darwin-arm64" ;;
                                x86_64-unknown-freebsd) output="$PROJECT_NAME-freebsd-amd64" ;;
                              esac
                              binary="$CARGO_TARGET_DIR/$target/release/$PROJECT_NAME"
                              case "$target" in *windows*) binary="$binary.exe" ;; esac
                              case "$target" in
                                *-unknown-linux-musl)
                                  if readelf -d "$binary" | grep -q NEEDED || readelf -l "$binary" | grep -q INTERP; then
                                    echo "Unexpected dynamic dependency in $target binary." >&2
                                    exit 1
                                  fi
                                  ;;
                                *-apple-darwin)
                                  dependencies="$(llvm23-otool -L "$binary" | sed -n '2,$s/ (compatibility.*//p')"
                                  for dependency in $dependencies; do
                                    case "$dependency" in /System/Library/*|/usr/lib/*) ;; *) echo "Unexpected macOS dependency: $dependency" >&2; exit 1 ;; esac
                                  done
                                  ;;
                                *-unknown-freebsd)
                                  dependencies="$(readelf -d "$binary" | sed -n 's/.*Shared library: \\[\\([^]]*\\)\\].*/\\1/p')"
                                  for dependency in $dependencies; do
                                    case "$dependency" in libc.so.*|libthr.so.*|libm.so.*|libutil.so.*|libgcc_s.so.*) ;; *) echo "Unexpected FreeBSD dependency: $dependency" >&2; exit 1 ;; esac
                                  done
                                  ;;
                                *windows*)
                                  imports="$(llvm23-objdump -p "$binary" | awk '/DLL Name:/ {print tolower($3)}')"
                                  for dependency in $imports; do
                                    case "$dependency" in kernel32.dll|advapi32.dll|bcrypt.dll|bcryptprimitives.dll|ntdll.dll|user32.dll|gdi32.dll|shell32.dll|ole32.dll|oleaut32.dll|combase.dll|rpcrt4.dll|ws2_32.dll|ucrtbase.dll|msvcrt.dll|winmm.dll|version.dll|shcore.dll|dwmapi.dll|imm32.dll|opengl32.dll|uxtheme.dll|api-ms-win-*.dll|ext-ms-win-*.dll) ;; *) echo "Unexpected Windows dependency: $dependency" >&2; exit 1 ;; esac
                                  done
                                  ;;
                              esac
                              cp "$binary" "$release_dir/$output"
                            done
                            for target in x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu x86_64-pc-windows-gnu aarch64-pc-windows-gnullvm x86_64-apple-darwin aarch64-apple-darwin; do
                              case "$target" in
                                x86_64-pc-windows-gnu) cargo build --release --features gui --target "$target" ;;
                                *) cargo zigbuild --release --features gui --target "$target" ;;
                              esac
                              case "$target" in
                                x86_64-unknown-linux-gnu) output="$PROJECT_NAME-gui-linux-amd64" ;;
                                aarch64-unknown-linux-gnu) output="$PROJECT_NAME-gui-linux-arm64" ;;
                                x86_64-pc-windows-gnu) output="$PROJECT_NAME-gui-windows-amd64.exe" ;;
                                aarch64-pc-windows-gnullvm) output="$PROJECT_NAME-gui-windows-arm64.exe" ;;
                                x86_64-apple-darwin) output="$PROJECT_NAME-gui-darwin-amd64" ;;
                                aarch64-apple-darwin) output="$PROJECT_NAME-gui-darwin-arm64" ;;
                              esac
                              binary="$CARGO_TARGET_DIR/$target/release/$PROJECT_NAME"
                              case "$target" in *windows*) binary="$binary.exe" ;; esac
                              case "$target" in
                                *-unknown-linux-gnu)
                                  dependencies="$(readelf -d "$binary" | sed -n 's/.*Shared library: \\[\\([^]]*\\)\\].*/\\1/p')"
                                  for dependency in $dependencies; do
                                    case "$dependency" in libc.so.6|libm.so.6|libdl.so.2|libpthread.so.0|librt.so.1|libgcc_s.so.1|ld-linux-x86-64.so.2|ld-linux-aarch64.so.1) ;; *) echo "Unexpected Linux GUI dependency: $dependency" >&2; exit 1 ;; esac
                                  done
                                  ;;
                                *-apple-darwin)
                                  dependencies="$(llvm23-otool -L "$binary" | sed -n '2,$s/ (compatibility.*//p')"
                                  for dependency in $dependencies; do
                                    case "$dependency" in /System/Library/*|/usr/lib/*) ;; *) echo "Unexpected macOS GUI dependency: $dependency" >&2; exit 1 ;; esac
                                  done
                                  ;;
                                *windows*)
                                  imports="$(llvm23-objdump -p "$binary" | awk '/DLL Name:/ {print tolower($3)}')"
                                  for dependency in $imports; do
                                    case "$dependency" in kernel32.dll|advapi32.dll|bcrypt.dll|bcryptprimitives.dll|ntdll.dll|user32.dll|gdi32.dll|shell32.dll|ole32.dll|oleaut32.dll|combase.dll|rpcrt4.dll|ws2_32.dll|ucrtbase.dll|msvcrt.dll|winmm.dll|version.dll|shcore.dll|dwmapi.dll|imm32.dll|opengl32.dll|uxtheme.dll|api-ms-win-*.dll|ext-ms-win-*.dll) ;; *) echo "Unexpected Windows GUI dependency: $dependency" >&2; exit 1 ;; esac
                                  done
                                  ;;
                              esac
                              cp "$binary" "$release_dir/$output"
                            done
                            cargo cyclonedx --format json --override-filename "$PROJECT_NAME-bom"
                            cp "$PROJECT_NAME-bom.json" "$release_dir/$PROJECT_NAME-bom.json"
                            git log --no-merges --format='- %s (%h)' "$(git describe --tags --abbrev=0 HEAD^ 2>/dev/null || git rev-list --max-parents=0 HEAD)..HEAD" > "$release_dir/RELEASE_NOTES.md"
                            if grep -nE '\$\{|\{\{|\{(project_name|project_org|version)\}' "$release_dir/RELEASE_NOTES.md"; then
                              echo 'Release notes contain an unexpanded variable or project placeholder.' >&2
                              exit 1
                            fi
                            find "$release_dir" -maxdepth 1 -type f -print | sed 's|.*/||' | sort > "$run_root/release-assets.list"
                            (cd "$release_dir" && xargs sha256sum < "$run_root/release-assets.list" > sha256.txt)
                            (cd "$release_dir" && xargs sha512sum < "$run_root/release-assets.list" > sha512.txt)
                        '''
                    }
                    archiveArtifacts artifacts: 'release-assets/*', fingerprint: true
                    withCredentials([string(credentialsId: env.JENKINS_RELEASE_CREDENTIAL_ID, variable: 'RELEASE_TOKEN')]) {
                        docker.image(env.BUILD_IMAGE).inside('--user 0:0') {
                            sh 'python3 scripts/publish-release.py'
                        }
                    }
                }
            }
        }
        stage('Docker') {
            when {
                anyOf {
                    branch 'main'
                    tag pattern: '.*', comparator: 'REGEXP'
                }
            }
            steps {
                script {
                    def commitId = sh(script: 'git rev-parse --short=7 HEAD', returnStdout: true).trim()
                    def buildEpoch = sh(script: 'date -u +%s', returnStdout: true).trim()
                    def buildDate = sh(script: "date -u -d '@${buildEpoch}' +%Y-%m-%dT%H:%M:%SZ", returnStdout: true).trim()
                    def version = env.TAG_NAME ? env.TAG_NAME.replaceFirst(/^[vV]/, '') : commitId
                    def tags = ["${env.REGISTRY}/${env.PROJECT_ORG}/${env.PROJECT_NAME}:${commitId}"]
                    if (env.TAG_NAME) {
                        if (env.TAG_NAME.endsWith('-beta')) {
                            tags << "${env.REGISTRY}/${env.PROJECT_ORG}/${env.PROJECT_NAME}:beta"
                        } else {
                            def monthTag = sh(script: "date -u -d '@${buildEpoch}' +%y%m", returnStdout: true).trim()
                            tags.addAll(["${env.REGISTRY}/${env.PROJECT_ORG}/${env.PROJECT_NAME}:${version}", "${env.REGISTRY}/${env.PROJECT_ORG}/${env.PROJECT_NAME}:latest", "${env.REGISTRY}/${env.PROJECT_ORG}/${env.PROJECT_NAME}:${monthTag}"])
                        }
                    }
                    withCredentials([string(credentialsId: env.JENKINS_PACKAGE_CREDENTIAL_ID, variable: 'REGISTRY_TOKEN')]) {
                        sh '''printf '%s' "$REGISTRY_TOKEN" | docker login "$REGISTRY" --username "$PROJECT_ORG" --password-stdin'''
                        tags.each { tag ->
                            sh "docker buildx build --platform linux/amd64,linux/arm64 --push --provenance=false --file docker/Dockerfile --tag '${tag}' --build-arg PROJECT_ORG='${env.PROJECT_ORG}' --build-arg PROJECT_NAME='${env.PROJECT_NAME}' --build-arg VERSION='${version}' --build-arg COMMIT_ID='${commitId}' --build-arg BUILD_EPOCH='${buildEpoch}' --build-arg BUILD_DATE='${buildDate}' ."
                        }
                        if (env.BRANCH_NAME == 'main' && fileExists('docker/Dockerfile.dev')) {
                            sh "docker buildx build --platform linux/amd64,linux/arm64 --push --provenance=false --file docker/Dockerfile.dev --tag '${env.REGISTRY}/${env.PROJECT_ORG}/${env.PROJECT_NAME}:devel' --build-arg PROJECT_ORG='${env.PROJECT_ORG}' --build-arg PROJECT_NAME='${env.PROJECT_NAME}' --build-arg VERSION=devel --build-arg COMMIT_ID='${commitId}' --build-arg BUILD_EPOCH='${buildEpoch}' --build-arg BUILD_DATE='${buildDate}' ."
                        }
                    }
                    if (env.DOCKER_USERNAME) {
                        def dockerOrg = env.DOCKER_ORG ?: env.DOCKER_USERNAME
                        def dockerRegistry = env.DOCKER_REGISTRY
                        withEnv(["DOCKER_REGISTRY_HOST=${dockerRegistry}", "DOCKER_REGISTRY_ORG=${dockerOrg}", "DOCKER_USERNAME=${env.DOCKER_USERNAME}"]) {
                            withCredentials([string(credentialsId: env.JENKINS_EXTERNAL_REGISTRY_CREDENTIAL_ID, variable: 'DOCKER_TOKEN')]) {
                                sh '''printf '%s' "$DOCKER_TOKEN" | docker login "$DOCKER_REGISTRY_HOST" --username "$DOCKER_USERNAME" --password-stdin'''
                                tags.each { tag ->
                                    def thirdPartyTag = tag.replaceFirst("^${java.util.regex.Pattern.quote(env.REGISTRY + '/' + env.PROJECT_ORG + '/' + env.PROJECT_NAME)}", "${dockerRegistry}/${dockerOrg}/${env.PROJECT_NAME}")
                                    sh "docker buildx build --platform linux/amd64,linux/arm64 --push --provenance=false --file docker/Dockerfile --tag '${thirdPartyTag}' --build-arg PROJECT_ORG='${dockerOrg}' --build-arg PROJECT_NAME='${env.PROJECT_NAME}' --build-arg VERSION='${version}' --build-arg COMMIT_ID='${commitId}' --build-arg BUILD_EPOCH='${buildEpoch}' --build-arg BUILD_DATE='${buildDate}' ."
                                }
                                if (env.BRANCH_NAME == 'main' && fileExists('docker/Dockerfile.dev')) {
                                    sh "docker buildx build --platform linux/amd64,linux/arm64 --push --provenance=false --file docker/Dockerfile.dev --tag '${dockerRegistry}/${dockerOrg}/${env.PROJECT_NAME}:devel' --build-arg PROJECT_ORG='${dockerOrg}' --build-arg PROJECT_NAME='${env.PROJECT_NAME}' --build-arg VERSION=devel --build-arg COMMIT_ID='${commitId}' --build-arg BUILD_EPOCH='${buildEpoch}' --build-arg BUILD_DATE='${buildDate}' ."
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    post {
        always {
            cleanWs(deleteDirs: true, notFailBuild: true)
        }
    }
}
