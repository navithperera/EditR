// The runtime packages, from NuGet at fixed versions, with only the x64 libraries kept. Their
// SHA-256 was taken after checking each package against the SHA-512 NuGet publishes for it.
// ONNX Runtime GenAI 0.14.1 needs ONNX Runtime 1.23 or later on DirectML.
const RUNTIME: &[File] = &[
    File {
        url: "https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntimegenai.directml/0.14.1/microsoft.ml.onnxruntimegenai.directml.0.14.1.nupkg",
        name: "onnxruntimegenai.nupkg",
        size: 4931998,
        sha256: "fc6a5bd9183bbcea2dde6be64a2da80bb15952033e95a9729429e5368fef0f29",
        extract: &["runtimes/win-x64/native/onnxruntime-genai.dll"],
    },
    File {
        url: "https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime.directml/1.24.4/microsoft.ml.onnxruntime.directml.1.24.4.nupkg",
        name: "onnxruntime.nupkg",
        size: 12458649,
        sha256: "57e9f11b73437bef7a309496135d4c1f96b1a8e9ddba60013fa27bfc1d788681",
        extract: &[
            "runtimes/win-x64/native/onnxruntime.dll",
            "runtimes/win-x64/native/onnxruntime_providers_shared.dll",
        ],
    },
    File {
        url: "https://api.nuget.org/v3-flatcontainer/microsoft.ai.directml/1.15.4/microsoft.ai.directml.1.15.4.nupkg",
        name: "directml.nupkg",
        size: 202292617,
        sha256: "4e7cb7ddce8cf837a7a75dc029209b520ca0101470fcdf275c1f49736a3615b9",
        extract: &["bin/x64-win/DirectML.dll"],
    },
];
