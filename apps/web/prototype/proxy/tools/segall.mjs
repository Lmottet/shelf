import { AutoModel, AutoProcessor, RawImage } from '@huggingface/transformers';

const id = 'onnx-community/BiRefNet_lite-ONNX';
const model = await AutoModel.from_pretrained(id, { dtype: 'fp32' });
const processor = await AutoProcessor.from_pretrained(id);
for (const n of process.argv.slice(2)) {
  const t = Date.now();
  const image = await RawImage.read(`../cat/${n}.jpg`);
  const { pixel_values } = await processor(image);
  const { output_image } = await model({ input_image: pixel_values });
  const mask = await RawImage.fromTensor(output_image[0].sigmoid().mul(255).to('uint8')).resize(image.width, image.height);
  await mask.save(`mask${n}.png`);
  console.log(n, image.width, image.height, Date.now() - t, 'ms');
}
